// SPDX-License-Identifier: MIT
//! Rebuild signed Force Bridge ETH transactions with Recipe and both ProtocolBundle checkers.
//! Based on the MIT iCKB admission study, see NOTICE.md.
use cellscript::{
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

// Bind the package and genesis from the archived lock, independently of transaction data.
fn stage(path: &Path, package: &str) {
    fs::create_dir_all(path.join("src")).unwrap();
    for file in ["src/main.cell", "Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("programs").join(package).join(file), path.join(file)).unwrap();
    }
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}

const TARGETS: [&str; 6] = ["unlock", "bridge", "light", "simple", "recipient", "native_recipient"];

fn main() {
    let build_only = std::env::args().nth(1).as_deref() == Some("--build");
    let work = Path::new("target/admission-review");
    let network = json!({"chain_id":"ckb_integration_test","genesis_hash":"0xb1308c5915db1ae2ed1511f83daf95224bbdef11e226d7054b5720b9efee90d5"});
    if std::env::args().nth(1).as_deref() == Some("--review") {
        return admit(work, &network, serde_json::from_slice(&fs::read(work.join("entries.json")).unwrap()).unwrap());
    }
    let mut entries = json!({});
    stage(&work.join("layout"), "layout");
    fs::copy("programs/layout/src/checked.cell", work.join("layout/src/checked.cell")).unwrap();
    for (i, name) in TARGETS.iter().enumerate() {
        let lock = *name == "unlock";
        let package = if lock { "lock" } else { "types" };
        let pkg = work.join(package);
        stage(&pkg, package);
        let path = pkg.canonicalize().unwrap();
        let root = camino::Utf8Path::from_path(&path).unwrap();
        let entry = if lock { EntrySelection::Lock((*name).into()) } else { EntrySelection::Action((*name).into()) };
        let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
        let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
        let [elf, metadata, record, map] = independent.bundle();
        let digest = sha(elf);
        eprintln!("{name} {} bytes {digest}", elf.len());
        assert_eq!(module.artifact(), elf);
        let (chain, genesis) = module.deployment_network();
        assert_eq!(network, json!({"chain_id":chain,"genesis_hash":genesis}));
        let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
        assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
        let public = fs::read(format!("target/artifacts/{name}.elf")).unwrap();
        assert_eq!(sha(elf), sha(&public), "published ELF differs for {name}");
        let filename = format!("{name}.elf");
        fs::write(work.join(&filename), elf).unwrap();
        let directory = work.join(name);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("metadata.json"), metadata).unwrap();
        fs::write(directory.join("record.json"), record).unwrap();
        fs::write(directory.join("map.json"), map).unwrap();
        let typed = serde_json::to_value(module.metadata()).unwrap();
        write(&directory.join("ordinary.json"), &typed);
        let mut descriptors = vec![];
        for (mode, file) in [("developer", "ordinary.json"), ("architect", "metadata.json")] {
            let status = Command::new(std::env::var("SDK_CLI").unwrap())
                .current_dir(&directory)
                .args(["gen-builder", "--metadata", file, "--target", "typescript", "--output", &format!("{mode}-sdk")])
                .status()
                .unwrap();
            assert!(status.success());
            let mut item = json!({"id":name,"package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
                "entry":{"kind":if lock{"lock"}else{"action"},"name":name},"script_role":if lock{"lock"}else{"type"},
                "files":{"artifact":filename,"metadata":format!("{name}/{file}"),"builder_manifest":format!("{name}/{mode}-sdk/cellscript-builder-manifest.json")},
                "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":null,
                "code_cell_dep":{"out_point":{"tx_hash":null,"index":i+6},"dep_type":"code"}}});
            if mode == "developer" {
                item["compiled_source"] = json!({"package":package,"environment":"dev"});
            } else {
                item["files"]["lowering_record"] = json!(format!("{name}/record.json"));
                item["files"]["source_map"] = json!(format!("{name}/map.json"));
            }
            descriptors.push(item);
        }
        let profile = &module.metadata().target_profile;
        assert_eq!(profile.minimum_vm_version, 2);
        assert_eq!(profile.deployment_hash_types, ["data2"]);
        let section = if lock { "locks" } else { "actions" };
        let action = typed[section].as_array().unwrap().iter().find(|entry| entry["name"] == *name).unwrap();
        entries[name] = json!({"descriptors":descriptors,"elf_bytes":elf.len(),"elf_sha256":digest,
            "public_sha256":sha(&public),"source_sha256":sha(&fs::read(pkg.join("src/main.cell")).unwrap()),
            "strict_issues":strict.issue_count,"proof_records":module.metadata().runtime.proof_plan.len(),
            "effects":action["effects"]});
    }
    write(&work.join("entries.json"), &entries);
    if !build_only {
        admit(work, &network, entries);
    }
}
fn admit(work: &Path, network: &Value, mut entries: Value) {
    let raw = fs::read("docs/signed.json").unwrap();
    let archive: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(archive["network"], *network);
    let saved = &archive["run"];
    let deploy = &saved["deployment"];
    let mut restored = deploy["tx"].clone();
    for (i, name) in [
        "eth-bridge-lockscript",
        "eth-bridge-typescript",
        "eth-light-client-typescript",
        "simple-eth-bridge-typescript",
        "eth-recipient-typescript",
        "simple_udt",
    ]
    .into_iter()
    .chain(TARGETS)
    .enumerate()
    {
        let elf = if i < 6 {
            fs::read(format!("target/reference/{name}")).unwrap()
        } else {
            fs::read(work.join(format!("{name}.elf"))).unwrap()
        };
        assert_eq!(restored["outputs_data"][i], json!({"sha256":sha(&elf)}));
        restored["outputs_data"][i] = json!(bytes(&elf));
        if i >= 6 {
            for d in entries[name]["descriptors"].as_array_mut().unwrap() {
                d["deployment"]["code_cell_dep"]["out_point"]["tx_hash"] = deploy["tx_hash"].clone();
            }
        }
    }
    assert_eq!(deploy["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    let mut steps = vec![];
    for mode in ["original", "native", "mixed"] {
        let mut parents = vec![deploy];
        for label in ["seed", "create", "update", "mint", "burn", "manage", "destroy"] {
            let receipt = &saved["trials"][mode][label];
            eprintln!("review {mode}/{label}");
            let row = review(work, network, &entries, mode, label, receipt, &parents);
            parents.push(receipt);
            steps.push(row);
        }
    }
    for name in TARGETS {
        entries[name].as_object_mut().unwrap().remove("descriptors");
    }
    write(
        &work.join("evidence.json"),
        &json!({
            "compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
            "public_compiler":fs::read_to_string("compiler.rev").unwrap().trim(),
            "signed_sha256":sha(&raw),"deployment":deploy["tx_hash"],"entries":entries,"network":network,"steps":steps
        }),
    );
}

fn review(
    work: &Path,
    network: &Value,
    entries: &Value,
    mode: &str,
    label: &str,
    receipt: &Value,
    parents: &[&Value],
) -> Value {
    assert_eq!(receipt["status"]["status"], "committed");
    let tx = &receipt["tx"];
    let original = unpack(tx);
    assert_eq!(receipt["tx_hash"], bytes(original.calc_tx_hash().as_slice()));
    let mut inputs = vec![];
    let mut slots = vec![];
    for (i, raw) in tx["inputs"].as_array().unwrap().iter().enumerate() {
        let prev = point(&raw["previous_output"]);
        let parent = parents.iter().find(|v| v["tx_hash"] == prev["tx_hash"]).unwrap();
        let mut source = cell(&parent["tx"], prev["index"].as_u64().unwrap() as usize);
        source["out_point"] = prev;
        source["since"] = json!(number(&raw["since"]));
        inputs.push(source);
        let raw = original.witnesses().get(i).unwrap().raw_data();
        let parsed = packed::WitnessArgs::from_slice(&raw).unwrap();
        assert!(parsed.input_type().is_none() && parsed.output_type().is_none());
        let lock = parsed.lock().to_opt().unwrap().raw_data();
        slots.push(json!({"lock":hash(&lock),"lock_bytes":bytes(&lock)}));
    }
    assert_eq!(slots.len(), original.witnesses().len());
    let outputs: Vec<_> = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect();
    let ins: Vec<_> = (0..inputs.len()).map(|i| format!("input-{i}")).collect();
    let outs: Vec<_> = (0..outputs.len()).map(|i| format!("output-{i}")).collect();
    let mut recipe = json!({"roots":["flow"],"actions":{"flow":{"inputs":ins,"outputs":outs,"children":[]}}});
    let deps: Vec<_> = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect();
    let mut dep_claims = vec![];
    let mut roles = vec![];
    let mut selected = vec![];
    for name in TARGETS {
        let mut ds = entries[name]["descriptors"].clone();
        let script_role = ds[0]["script_role"].as_str().unwrap().to_owned();
        let code = format!("0x{}", ds[0]["deployment"]["artifact_hash"].as_str().unwrap());
        let mut found = None;
        for (loc, ports, cells) in [("input", &ins, &inputs), ("output", &outs, &outputs)] {
            if script_role == "lock" && loc == "output" {
                continue;
            }
            for (port, c) in ports.iter().zip(cells) {
                let s = &c[&script_role];
                if s["code_hash"] == code {
                    assert_eq!(s["hash_type"], "data2");
                    found.get_or_insert((loc, port, s));
                }
            }
        }
        let Some((loc, port, s)) = found else { continue };
        assert!(deps.contains(&ds[0]["deployment"]["code_cell_dep"]));
        for d in ds.as_array_mut().unwrap() {
            d["deployment"]["script"] = s.clone();
        }
        recipe["actions"]["flow"]["children"].as_array_mut().unwrap().push(json!(name));
        recipe["actions"][name] = json!({"entry":{"entry":ds[0]["entry"],"location":loc,"port":port,"slot_action":"flow","script_role":script_role,"script":s}});
        for (location, ports, cells) in [("input", &ins, &inputs), ("output", &outs, &outputs)] {
            for (i, (port, c)) in ports.iter().zip(cells).enumerate() {
                roles.push(json!({"artifact":name,"name":port,"location":location,"index":i,"ownership":"shared-read",
                   "expected_lock":c["lock"],"expected_type":c["type"],"cell_commitment":c["cell_commitment"],"exact_capacity":c["capacity"]}));
            }
        }
        for (i, d) in deps.iter().enumerate() {
            dep_claims.push(json!({"artifact":name,"name":format!("dependency-{i}"),"index":i,"cell_dep":d}));
        }
        selected.push((name, ds));
    }
    assert_eq!(selected.is_empty(), mode == "original");
    let parse = |recipe: Value| serde_json::from_value::<Recipe>(recipe).unwrap().plan().unwrap();
    let plan = parse(recipe.clone());
    let bind = |ports: &[String], cells: Vec<Value>| {
        ports.iter().zip(cells).map(|(p, c)| (RecipeRole::new("flow", p), c)).collect()
    };
    let inputs = plan.bind_inputs(bind(&ins, inputs)).unwrap();
    let outputs = plan.bind_outputs(bind(&outs, outputs)).unwrap();
    let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
      "transaction":{"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
        "header_deps":tx["header_deps"],"witnesses":slots,"fee_policy_hash":hash(b"one-CKB-fixture-fee"),
        "change_policy_hash":hash(b"exact-outputs")},"roles":roles,"header_deps":[],"cell_deps":dep_claims,"witnesses":[]});
    let mut result = json!({"mode":mode,"transition":label,"tx_hash":receipt["tx_hash"],"signed_sha256":sha(original.as_slice()),
        "bytes":original.as_slice().len(),"recipe":recipe});
    let mut reports = vec![];
    for (i, method) in ["developer", "architect"].into_iter().enumerate() {
        let path = work.join(format!("{mode}-{label}-{method}.json"));
        input["artifacts"] = json!(selected.iter().map(|(_, d)| &d[i]).collect::<Vec<_>>());
        write(&path, &input);
        let check = |p: &Path| if i == 0 { check_compiled_protocol_bundle_file(p) } else { check_protocol_bundle_file(p) };
        let response = check(&path);
        if selected.is_empty() {
            let error = response.unwrap_err();
            assert!(error.message.contains("ProtocolBundle must contain between 1 and"), "{error:?}");
            result[method] = json!({"admitted":false,"reason":error.message});
            continue;
        }
        let report = response.unwrap();
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        for (name, _) in &selected {
            assert_eq!(report.evidence.metadata_transaction_validation[*name].status, "ok");
        }
        if label == "mint" {
            let probe = work.join("changed.json");
            let mut changed = input.clone();
            let mut content = decode(&slots[0]["lock_bytes"]);
            content[0] ^= 1;
            changed["transaction"]["witnesses"][0]["lock_bytes"] = json!(bytes(&content));
            write(&probe, &changed);
            assert!(check(&probe).unwrap_err().message.contains("witness[0].lock_bytes does not match"));
            let mut changed = input.clone();
            changed["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
            write(&probe, &changed);
            assert!(check(&probe).unwrap().conflicts.iter().any(|c| c.code == "PB203"));
        }
        reports.push(report);
    }
    if selected.is_empty() {
        return result;
    }
    let [dev, arch] = reports.as_slice() else { unreachable!() };
    plan.check_compiled_projection(&dev.bundle).unwrap();
    plan.check_bundle(&arch.bundle).unwrap();
    let mut wrong = recipe.clone();
    wrong["actions"][selected[0].0]["entry"]["script"]["args"] = json!("0x1234");
    let wrong = parse(wrong);
    assert!(wrong.check_compiled_projection(&dev.bundle).is_err());
    assert!(wrong.check_bundle(&arch.bundle).is_err());
    let d = serde_json::to_vec(&dev).unwrap();
    let a = serde_json::to_vec(&arch).unwrap();
    assert!(materialize_protocol_bundle_report(&d).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&d, &arch.bundle_hash).is_err());
    let (x, dx) = materialize_compiled_protocol_bundle_report(&d, &dev.bundle_hash).unwrap();
    let (y, dy) = materialize_protocol_bundle_report(&a).unwrap();
    assert_eq!(dx.script_groups, dy.script_groups);
    assert_eq!(dx.script_groups.len(), selected.len());
    assert_eq!(dx.artifact_assurance, "compiled-source");
    assert_eq!(dy.artifact_assurance, "independent");
    for (method, materialized, ev) in [("developer", x, dx), ("architect", y, dy)] {
        assert_eq!(materialized.data().as_slice(), original.as_slice());
        assert_eq!(ev.raw_transaction_hash, receipt["tx_hash"]);
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, 100_000_000);
        for (name, _) in &selected {
            let id = script_hash(&recipe["actions"][name]["entry"]["script"]);
            assert!(ev.script_groups.iter().any(|s| s.script_hash == id));
        }
        result[method] = json!({"admitted":true,"assurance":ev.artifact_assurance,"fee_shannons":ev.fee_shannons,"signed_bytes_equal":true});
        result["groups"] = json!(ev.script_groups);
    }
    result
}
