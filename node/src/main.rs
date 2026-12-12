// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript iCKB research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

#[path = "../../tests/support/bridge.rs"]
mod bridge;
use bridge::*;

fn user() -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":SECP,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

fn witness(signature: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::copy_from_slice(signature)).pack()).build().as_slice().to_vec()
}

// Each trial has a single secp group. Some transitions co-spend the light and ownership Cells.
fn sign(tx: &mut Value, index: usize, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(rpc.inputs.len() == rpc.witnesses.len() && index < rpc.inputs.len());
    let packed: packed::Transaction = rpc.into();
    let empty = witness(&[0; 65]);
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    preimage.extend((empty.len() as u64).to_le_bytes());
    preimage.extend(empty);
    for item in packed.witnesses().into_iter().skip(index + 1) {
        let raw = item.raw_data();
        preimage.extend((raw.len() as u64).to_le_bytes());
        preimage.extend(raw);
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][index] = json!(hex0x(&witness(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";

const FUND: u64 = 12_000;
pub const NAMES: [&str; 12] = [
    "eth-bridge-lockscript",
    "eth-bridge-typescript",
    "eth-light-client-typescript",
    "simple-eth-bridge-typescript",
    "eth-recipient-typescript",
    "simple_udt",
    "unlock",
    "bridge",
    "light",
    "simple",
    "recipient",
    "native_recipient",
];
const TRIALS: [(&str, [usize; 5]); 3] =
    [("original", [0, 1, 2, 3, 4]), ("native", [6, 7, 8, 9, 11]), ("mixed", [0, 7, 2, 9, 10])];
fn binaries(root: &Path, research: bool) -> Result<Vec<Vec<u8>>> {
    let mut all = vec![];
    let report: Value = serde_json::from_slice(&fs::read(root.join("docs/compiler.json"))?)?;
    for (i, name) in NAMES.iter().enumerate() {
        let bin = if i < 6 {
            fs::read(root.join(format!("target/reference/{name}")))?
        } else {
            let prefix = if research { "admission-review" } else { "artifacts" };
            fs::read(root.join(format!("target/{prefix}/{name}.elf")))?
        };
        if i < 6 || !research {
            let section = if i < 6 {
                &report["reference"][["unlock", "bridge", "light", "simple", "recipient", "sudt"][i]]
            } else {
                &report["entries"][name]
            };
            let key = if i < 6 { "sha256" } else { "elf_sha256" };
            ensure!(section[key] == sha256_hex(&bin).trim_start_matches("0x"), "binary identity {name}");
        }
        all.push(bin);
    }
    Ok(all)
}
fn script(value: &Value) -> Result<packed::Script> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Script>(value.clone())?.into())
}
fn hash(value: &Value) -> Result<Vec<u8>> {
    Ok(script(value)?.calc_script_hash().as_slice().to_vec())
}
fn point_bytes(tx: &Value, index: u32) -> Result<Vec<u8>> {
    let base = packed::Byte32::from_slice(&decode_hex(committed_transaction_hash(tx)?)?)?;
    Ok(packed::OutPoint::new(base, index).as_slice().to_vec())
}
fn asset(code: &[Vec<u8>], entry: usize, args: &[u8]) -> Value {
    json!({"code_hash":ckb_hash_hex(&code[entry]),"hash_type":if entry<6{"data"}else{"data2"},"args":hex0x(args)})
}
fn cell(amount: u64, lock: &Value, ty: &Value) -> Value {
    let mut out = output(amount * SHANNONS, lock);
    out["type"] = ty.clone();
    out
}

fn deployment(net: &mut CkbDevnet, genesis: &str, code: &[Vec<u8>], wallet: &Value) -> Result<Value> {
    let always = always_success_lock("0x");
    let amounts: Vec<_> = code.iter().map(|elf| (elf.len() as u64 + 100) * SHANNONS).collect();
    let need = amounts.iter().sum::<u64>() + TRIALS.len() as u64 * FUND * SHANNONS;
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    let mut outputs = amounts.iter().map(|&cap| output(cap, &always)).collect::<Vec<_>>();
    outputs.extend(vec![output(FUND * SHANNONS, wallet); TRIALS.len()]);
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - need, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(genesis)])?;
    tx["outputs_data"] = json!(
        tx["outputs_data"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, _)| if i < code.len() { hex0x(&code[i]) } else { "0x".into() })
            .collect::<Vec<_>>()
    );
    commit(net, &tx, "deploy and fund isolated wallets")
}

fn code_dep(source: &Value, i: usize) -> Result<Value> {
    Ok(json!({"dep_type":"code","out_point":out_point(committed_transaction_hash(source)?,i as u64)}))
}

fn deny(net: &CkbDevnet, tx: &Value, label: &str, source: &str, code: &str, exit: i64) -> Result<Value> {
    let mut observation = net.dry_run_rejects(tx, label, Some(source), Some(code), Some(exit))?;
    observation["tx"] = tx.clone();
    observation["expected_exit"] = json!(exit);
    observation["group"] = json!(source);
    observation["code_hash"] = json!(code);
    Ok(observation)
}

fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>]) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (owner_key, owner) = user()?;
    let (recipient_key, recipient) = user()?;
    let mut deployment = deployment(net, cellbase, code, &owner)?;
    let mut trials = json!({});
    for (index, (name, [lock_id, bridge_id, light_id, simple_id, recipient_id])) in TRIALS.into_iter().enumerate() {
        let deps = |entries: &[usize]| -> Result<Vec<Value>> {
            let mut out = vec![json!({"dep_type":"dep_group","out_point":out_point(groups,0)})];
            for &entry in entries {
                out.push(code_dep(&deployment, entry)?);
            }
            Ok(out)
        };
        let mut denied = vec![];
        let slot = code.len() + index;
        let light = asset(code, light_id, &point_bytes(&deployment, slot as u32)?);
        let simple = asset(code, simple_id, &hash(&owner)?);
        let mut seed = build(
            &[input(&deployment, slot as u64)],
            vec![cell(2000, &owner, &light), cell(2000, &owner, &simple), output(7999 * SHANNONS, &owner)],
            deps(&[light_id, simple_id])?,
        )?;
        seed["outputs_data"][0] = json!(hex0x(&[0; 48]));
        denied.push(deny(net, &seed, "unsigned seed", "Inputs[0].Lock", SECP, -2)?);
        let mut stale = seed.clone();
        stale["outputs"][0]["type"]["args"] = json!(hex0x(&[0; 36]));
        sign(&mut stale, 0, &owner_key)?;
        denied.push(deny(
            net,
            &stale,
            "wrong light ID",
            "Outputs[0].Type",
            &ckb_hash_hex(&code[light_id]),
            if light_id < 6 { -1 } else { 5 },
        )?);
        sign(&mut seed, 0, &owner_key)?;
        let seed = commit(net, &seed, &format!("{name} bootstrap"))?;

        // The replay OutPoint must exist before we can bind it into a receipt.
        let arguments = args(&hash(&light)?);
        let lock = asset(code, lock_id, &arguments);
        let token = asset(code, 5, &hash(&lock)?);
        let ty = asset(code, bridge_id, &[hash(&lock)?, hash(&recipient)?].concat());
        let mut create =
            build(&[input(&seed, 2)], vec![cell(4000, &lock, &ty), cell(3998, &lock, &ty)], deps(&[bridge_id])?)?;
        create["outputs_data"] = json!(vec![hex0x(&type_data(script(&owner)?.as_slice(), 8)); 2]);
        sign(&mut create, 0, &owner_key)?;
        let create = commit(net, &create, &format!("{name} create bridge"))?;
        let proof = proof(Some((script(&recipient)?.as_slice(), &point_bytes(&create, 0)?)));
        ensure!(proof.recipient == script(&recipient)?.as_slice());
        let mut update = build(
            &[input(&seed, 0), input(&seed, 1)],
            vec![cell(2000, &owner, &light), output(1999 * SHANNONS, &owner)],
            deps(&[light_id, simple_id])?,
        )?;
        update["outputs_data"][0] = json!(hex0x(&proof.data));
        update["witnesses"][1] = json!(hex0x(&witness(b"owner")));
        sign(&mut update, 0, &owner_key)?;
        let update = commit(net, &update, &format!("{name} bind synthetic header and spend simple"))?;

        let mut dep = vec![code_dep(&update, 0)?];
        dep.extend(deps(&[lock_id, bridge_id, 5])?);
        if lock_id != 0 {
            dep.push(code_dep(&deployment, 0)?);
        }
        let mut mint = build(
            &[input(&create, 0), input(&update, 1)],
            vec![cell(2000, &recipient, &token), cell(2000, &owner, &token), output(1998 * SHANNONS, &owner)],
            dep,
        )?;
        mint["outputs_data"][0] = json!(hex0x(&[92u128.to_le_bytes().as_slice(), EXTRA].concat()));
        mint["outputs_data"][1] = json!(hex0x(&8u128.to_le_bytes()));
        mint["witnesses"][0] = json!(hex0x(&witness(&lock_payload(0, &proof.spv, &[0], &proof.smt))));
        sign(&mut mint, 1, &owner_key)?;
        let mut wrong = mint.clone();
        let mut corrupt = proof.smt.clone();
        corrupt[4] ^= 1;
        wrong["witnesses"][0] = json!(hex0x(&witness(&lock_payload(0, &proof.spv, &[0], &corrupt))));
        denied.push(deny(
            net,
            &wrong,
            "invalid header commitment",
            "Inputs[0].Lock",
            &ckb_hash_hex(&code[lock_id]),
            if lock_id == 0 { -1 } else { 1 },
        )?);
        let mut excess = mint.clone();
        excess["outputs_data"][0] = json!(hex0x(&[93u128.to_le_bytes().as_slice(), EXTRA].concat()));
        sign(&mut excess, 1, &owner_key)?;
        denied.push(deny(
            net,
            &excess,
            "excess mint",
            "Inputs[0].Lock",
            &ckb_hash_hex(&code[lock_id]),
            if lock_id == 0 { -1 } else { 5 },
        )?);
        let mint = commit(net, &mint, &format!("{name} mint"))?;

        let receipt = asset(code, recipient_id, &[]);
        let mut burn = build(
            &[input(&mint, 0)],
            vec![cell(1000, &recipient, &receipt), cell(999, &recipient, &token)],
            deps(&[5, recipient_id])?,
        )?;
        let code_hash = ckb_hash(&code[lock_id]);
        burn["outputs_data"][0] = json!(hex0x(&burn_data(&code_hash, &arguments, 90, 1)));
        burn["outputs_data"][1] = json!(hex0x(&2u128.to_le_bytes()));
        let mut mismatch = burn.clone();
        mismatch["outputs_data"][0] = json!(hex0x(&burn_data(&code_hash, &arguments, 91, 1)));
        sign(&mut mismatch, 0, &recipient_key)?;
        denied.push(deny(
            net,
            &mismatch,
            "burn discrepancy",
            "Outputs[0].Type",
            &ckb_hash_hex(&code[recipient_id]),
            if recipient_id < 6 { -1 } else { 5 },
        )?);
        sign(&mut burn, 0, &recipient_key)?;
        let burn = commit(net, &burn, &format!("{name} burn"))?;

        let mut manage = build(
            &[input(&create, 1), input(&mint, 2)],
            vec![output(5995 * SHANNONS, &owner)],
            deps(&[lock_id, bridge_id])?,
        )?;
        manage["witnesses"][0] = json!(hex0x(&witness(&lock_payload(1, &[], &[], &[]))));
        let mut unauthorized = build(
            &[input(&create, 1), input(&burn, 0)],
            vec![output(4997 * SHANNONS, &recipient)],
            deps(&[lock_id, bridge_id, recipient_id])?,
        )?;
        unauthorized["witnesses"][0] = manage["witnesses"][0].clone();
        sign(&mut unauthorized, 1, &recipient_key)?;
        denied.push(deny(
            net,
            &unauthorized,
            "not the bridge owner",
            "Inputs[0].Type",
            &ckb_hash_hex(&code[bridge_id]),
            if bridge_id < 6 { -1 } else { 5 },
        )?);
        sign(&mut manage, 1, &owner_key)?;
        let manage = commit(net, &manage, &format!("{name} manage"))?;

        let mut destroy = build(&[input(&burn, 0)], vec![output(999 * SHANNONS, &recipient)], deps(&[recipient_id])?)?;
        sign(&mut destroy, 0, &recipient_key)?;
        let destroy = commit(net, &destroy, &format!("{name} destroy receipt"))?;
        trials[name] = json!({"seed":seed,"create":create,"update":update,"mint":mint,"burn":burn,"manage":manage,"destroy":destroy,"denied":denied});
    }
    for (i, bin) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(bin)});
    }
    Ok(json!({"deployment":deployment,"trials":trials,"genesis_cellbase":cellbase,"genesis_dep_groups":groups}))
}
fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let research = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--admission") => true,
        _ => bail!("unknown deployment"),
    };
    let code = binaries(Path::new("."), research)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run = run(&mut net, &genesis, &code)?;
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
