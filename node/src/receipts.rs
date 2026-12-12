// SPDX-License-Identifier: MIT
//! Recover wallet signatures, rebuild commitments and replay every signed path.
//! Adapted from the MIT iCKB local replay utilities, see NOTICE.md.
use super::*;
use cost_measurement::{CycleObservation, measure_group};
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

pub(super) fn verify_signature(receipt: &Value, index: usize, source: &Value, output: usize) -> Result<()> {
    let tx = &receipt["tx"];
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(tx["inputs"][index]["previous_output"] == out_point(committed_transaction_hash(source)?, output as u64));
    ensure!(packed.raw().inputs().len() == packed.witnesses().len());
    let witness_args = packed::WitnessArgs::from_slice(&packed.witnesses().get(index).unwrap().raw_data())?;
    let bytes = witness_args.lock().to_opt().context("signature missing")?.raw_data();
    ensure!(bytes.len() == 65 && witness_args.as_slice() == witness(&bytes));
    let sig = RecoverableSignature::from_compact(&bytes[..64], RecoveryId::try_from(i32::from(bytes[64]))?)?;
    let placeholder = witness(&[0; 65]);
    let mut data = packed.calc_tx_hash().as_slice().to_vec();
    data.extend((placeholder.len() as u64).to_le_bytes());
    data.extend(placeholder);
    for item in packed.witnesses().into_iter().skip(index + 1) {
        let raw = item.raw_data();
        data.extend((raw.len() as u64).to_le_bytes());
        data.extend(raw);
    }
    let digest = Message::from_digest(ckb_hash(&data));
    let public = Secp256k1::new().recover_ecdsa(&digest, &sig)?;
    let lock = &source["tx"]["outputs"][output]["lock"];
    ensure!(lock["hash_type"] == "data");
    ensure!(lock["args"] == hex0x(&ckb_hash(&public.serialize())[..20]));
    ensure!(lock["code_hash"] == "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649");
    Ok(())
}

pub(super) fn unpack(raw: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(raw.clone())?.into())
}

pub(super) fn insert(vm: &mut Vm, raw: &Value, receipt: &Value) -> Result<packed::Transaction> {
    let tx = unpack(raw)?;
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    for (i, cell) in tx.raw().outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), u32::try_from(i)?);
        ensure!(vm.get_cell(&out).is_none());
        let data = tx.raw().outputs_data().get(i).context("output data")?.raw_data();
        vm.create_cell_with_out_point(out, cell, data);
    }
    Ok(tx)
}

use ckb_testtool::{ckb_chain_spec::ChainSpec, ckb_script::ScriptGroupType, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis =
        ChainSpec::load_from(&resource).and_then(|spec| spec.build_genesis()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}

fn replay_groups(vm: &Vm, name: &str, receipt: &Value, tx: &TransactionView) -> Result<()> {
    let total = vm.verify_tx(tx, LIMIT)?;
    ensure!(receipt["cycles"] == format!("0x{total:x}"));
    let mut costs = Vec::new();
    let mut inputs = Vec::new();
    let mut locks = Vec::new();
    for input in tx.inputs() {
        let cell = vm.get_cell(&input.previous_output()).context("parent cell")?.0;
        if !locks.contains(&cell.lock()) {
            locks.push(cell.lock());
        }
        inputs.push(cell);
    }
    let mut types = Vec::new();
    for cell in inputs.into_iter().chain(tx.outputs()) {
        if let Some(script) = cell.type_().to_opt()
            && !types.contains(&script)
        {
            types.push(script);
        }
    }
    let groups = locks.iter().map(|s| (s, ScriptGroupType::Lock)).chain(types.iter().map(|s| (s, ScriptGroupType::Type)));
    for (script, role) in groups {
        let measured = measure_group(vm, tx, script, role, LIMIT);
        let CycleObservation::Measured { cycles, exit_code: 0 } = measured.observation else {
            bail!("unexpected {name} group result {measured:?}");
        };
        costs.push(cycles);
    }
    ensure!(costs.iter().sum::<u64>() == total);
    eprintln!("{name} {} {costs:?} = {total}", receipt["tx_hash"]);
    Ok(())
}

fn replay(report: &Value, research: bool) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let run = &report["run"];
    let revision = include_str!("../ckb.rev").trim();
    ensure!(
        report["revision"] == revision
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7]))
    );
    ensure!(decode_hex(report["binary_sha256"].as_str().context("binary identity")?)?.len() == 32);
    let mut vm = genesis(root, &report["network"], run)?;
    let groups = run["genesis_dep_groups"].as_str().context("dep groups")?;
    let code = binaries(root, research)?;
    let _ = groups;
    let deployment = &run["deployment"];
    let mut raw = deployment["tx"].clone();
    for (i, elf) in code.iter().enumerate() {
        ensure!(raw["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        raw["outputs_data"][i] = json!(hex0x(elf));
        ensure!(raw["outputs"][i] == output((elf.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
    }

    let wallet = &raw["outputs"][code.len()]["lock"];
    ensure!(wallet["code_hash"] == SECP && wallet["hash_type"] == "data");
    for i in 0..3 {
        ensure!(raw["outputs"][code.len() + i] == output(FUND * SHANNONS, wallet));
    }
    let mut height = block(deployment, &insert(&mut vm, &raw, deployment)?.into_view())?.number();
    let mut spent = std::collections::HashSet::new();
    for (i, (name, [lock_id, bridge_id, light_id, simple_id, recipient_id])) in TRIALS.into_iter().enumerate() {
        let t = &run["trials"][name];
        let seed = &t["seed"];
        let create = &t["create"];
        let update = &t["update"];
        let mint = &t["mint"];
        let burn = &t["burn"];
        let slot = code.len() + i;
        let light = asset(&code, light_id, &point_bytes(deployment, slot as u32)?);
        let simple = asset(&code, simple_id, &hash(wallet)?);
        let arguments = args(&hash(&light)?);
        let lock = asset(&code, lock_id, &arguments);
        let token = asset(&code, 5, &hash(&lock)?);
        let recipient = &mint["tx"]["outputs"][0]["lock"];
        ensure!(recipient != wallet);
        let ty = asset(&code, bridge_id, &[hash(&lock)?, hash(recipient)?].concat());
        let receipt = asset(&code, recipient_id, &[]);
        let proof = proof(Some((script(recipient)?.as_slice(), &point_bytes(create, 0)?)));
        ensure!(seed["tx"]["outputs"][0] == cell(2000, wallet, &light));
        ensure!(seed["tx"]["outputs"][1] == cell(2000, wallet, &simple));
        for j in 0..2 {
            ensure!(create["tx"]["outputs"][j]["type"] == ty && create["tx"]["outputs"][j]["lock"] == lock);
            ensure!(create["tx"]["outputs_data"][j] == hex0x(&type_data(script(wallet)?.as_slice(), 8)));
        }
        ensure!(update["tx"]["outputs_data"][0] == hex0x(&proof.data));
        ensure!(update["tx"]["outputs"][0] == cell(2000, wallet, &light));
        ensure!(mint["tx"]["cell_deps"][0] == code_dep(update, 0)?);
        ensure!(mint["tx"]["witnesses"][0] == hex0x(&witness(&lock_payload(0, &proof.spv, &[0], &proof.smt))));
        ensure!(mint["tx"]["outputs"][0] == cell(2000, recipient, &token));
        ensure!(mint["tx"]["outputs"][1] == cell(2000, wallet, &token));
        ensure!(mint["tx"]["outputs_data"][0] == hex0x(&[92u128.to_le_bytes().as_slice(), EXTRA].concat()));
        ensure!(mint["tx"]["outputs_data"][1] == hex0x(&8u128.to_le_bytes()));
        ensure!(burn["tx"]["outputs"][0] == cell(1000, recipient, &receipt));
        ensure!(burn["tx"]["outputs"][1] == cell(999, recipient, &token));
        ensure!(burn["tx"]["outputs_data"][0] == hex0x(&burn_data(&ckb_hash(&code[lock_id]), &arguments, 90, 1)));
        ensure!(burn["tx"]["outputs_data"][1] == hex0x(&2u128.to_le_bytes()));
        ensure!(t["manage"]["tx"]["witnesses"][0] == hex0x(&witness(&lock_payload(1, &[], &[], &[]))));
        for (action, index, source, at, extra) in [
            ("seed", 0, deployment, slot, None),
            ("create", 0, seed, 2, None),
            ("update", 0, seed, 0, Some((1, seed, 1))),
            ("mint", 1, update, 1, Some((0, create, 0))),
            ("burn", 0, mint, 0, None),
            ("manage", 1, mint, 2, Some((0, create, 1))),
            ("destroy", 0, burn, 0, None),
        ] {
            let step = &t[action];
            verify_signature(step, index, source, at)?;
            let signed = &step["tx"];
            if let Some((other, prev, num)) = extra {
                ensure!(signed["inputs"][other]["previous_output"] == out_point(committed_transaction_hash(prev)?, num));
            }
            let tx = insert(&mut vm, signed, step)?.into_view();
            ensure!(tx.inputs().len() == if extra.is_some() { 2 } else { 1 });
            let header = block(step, &tx)?;
            ensure!(header.number() > height);
            height = header.number();
            let mut capacity = 0u64;
            for input in tx.inputs() {
                let prev = input.previous_output();
                ensure!(spent.insert(prev.clone()));
                let c = vm.get_cell(&prev).context("input Cell")?.0;
                capacity += Unpack::<u64>::unpack(&c.capacity());
            }
            let amount = tx.outputs().into_iter().map(|c| Unpack::<u64>::unpack(&c.capacity())).sum::<u64>();
            ensure!(capacity == amount + SHANNONS);
            replay_groups(&vm, action, step, &tx)?;
        }
        let denied = t["denied"].as_array().context("denied")?;
        ensure!(denied.len() == 6);
        let expected = |id: usize| if id < 6 { -1 } else { 5 };
        let controls = [
            ("unsigned seed", "Inputs[0].Lock", SECP.to_owned(), -2i8),
            ("wrong light ID", "Outputs[0].Type", ckb_hash_hex(&code[light_id]), expected(light_id)),
            ("invalid header commitment", "Inputs[0].Lock", ckb_hash_hex(&code[lock_id]), if lock_id == 0 { -1 } else { 1 }),
            ("excess mint", "Inputs[0].Lock", ckb_hash_hex(&code[lock_id]), expected(lock_id)),
            ("burn discrepancy", "Outputs[0].Type", ckb_hash_hex(&code[recipient_id]), expected(recipient_id)),
            ("not the bridge owner", "Inputs[0].Type", ckb_hash_hex(&code[bridge_id]), expected(bridge_id)),
        ];
        for (k, (label, source, id, exit)) in controls.into_iter().enumerate() {
            let control = &denied[k];
            ensure!(control["label"] == label && control["status"] == "rejected" && control["matched_expected"] == true);
            ensure!(control["group"] == source && control["code_hash"] == id && control["expected_exit"] == exit);
            ensure!(control["expected"] == json!({"data_hash":id,"source":source,"error_code":exit}));
            let body = &control["tx"];
            let tx = unpack(body)?.into_view();
            match k {
                0 => ensure!(body["witnesses"] == json!(["0x"])),
                1 => verify_signature(control, 0, deployment, slot)?,
                2 | 3 => verify_signature(control, 1, update, 1)?,
                4 => verify_signature(control, 0, mint, 0)?,
                5 => verify_signature(control, 1, burn, 0)?,
                _ => unreachable!(),
            }
            let cell = if source.starts_with("Inputs") {
                vm.get_cell(&tx.inputs().get(0).context("first input")?.previous_output()).context("source")?.0
            } else {
                tx.outputs().get(0).context("first output")?
            };
            let (script, role) = if source.ends_with(".Lock") {
                (cell.lock(), ScriptGroupType::Lock)
            } else {
                (cell.type_().to_opt().context("type")?, ScriptGroupType::Type)
            };
            ensure!(hex0x(script.code_hash().as_slice()) == id);
            let result = measure_group(&vm, &tx, &script, role, LIMIT);
            ensure!(
                matches!(result.observation,CycleObservation::Measured{exit_code,..} if exit_code==exit),
                "{label}: {result:?}"
            );
            ensure!(vm.verify_tx(&tx, LIMIT).is_err());
        }
    }
    Ok(())
}

fn archive() -> Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    Ok(serde_json::from_slice(&fs::read(root.join("docs/signed.json"))?)?)
}

#[test]
fn signed_transitions() -> Result<()> {
    replay(&archive()?, false)
}

#[test]
fn changed_evidence_is_rejected() -> Result<()> {
    let mut report = archive()?;
    report["run"]["trials"]["original"]["mint"]["tx"]["witnesses"][0] = json!("0x");
    ensure!(replay(&report, false).is_err());
    let mut report = archive()?;
    report["run"]["trials"]["original"]["seed"]["header"]["transactions_root"] = json!(hex0x(&[0; 32]));
    ensure!(replay(&report, false).is_err());
    Ok(())
}

#[test]
#[ignore = "Separate local node or research-compiler receipt"]
fn replay_fresh_chain() -> Result<()> {
    let root = std::env::var("RUN_DIR")?;
    let report: Value = serde_json::from_slice(&fs::read(Path::new(&root).join("signed.json"))?)?;
    replay(&report, std::env::var_os("FORCE_RESEARCH").is_some())
}
