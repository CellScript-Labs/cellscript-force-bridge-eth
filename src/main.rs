// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript_force_bridge_eth::{compile, sha};
use serde_json::json;
use std::fs;

fn main() {
    let mut report = json!({});
    for file in ["Cell.toml", "Cell.lock", "src/main.cell", "src/checked.cell"] {
        report["layout"][file] = json!(sha(&fs::read(format!("programs/layout/{file}")).unwrap()));
    }
    for name in ["light", "simple", "bridge", "recipient", "native_recipient", "unlock"] {
        let package = if name == "unlock" { "programs/lock" } else { "programs/types" };
        let metadata = compile(package, name, Utf8Path::new("target/artifacts"), Default::default());
        println!("{} {} bytes, {} proof records", name, metadata["elf_bytes"], metadata["proof_records"]);
        report["entries"][name] = metadata;
    }
    for (name, file) in [
        ("unlock", "eth-bridge-lockscript"),
        ("light", "eth-light-client-typescript"),
        ("bridge", "eth-bridge-typescript"),
        ("simple", "simple-eth-bridge-typescript"),
        ("recipient", "eth-recipient-typescript"),
        ("sudt", "simple_udt"),
    ] {
        let program = fs::read(format!("target/reference/{file}")).unwrap();
        report["reference"][name] = json!({
            "bytes":program.len(), "sha256":sha(&program), "data_hash":hex::encode(ckb_hash::blake2b_256(&program))
        });
    }
    assert_eq!(report["reference"]["unlock"]["data_hash"], report["entries"]["unlock"]["trusted_verifier"]["code_hash"]);
    assert_eq!(report["reference"]["sudt"]["data_hash"], "e1e354d6d643ad42724d40967e334984534e0367405c5ae42a9d7d63d77df419");
    fs::write("target/compiler.json", serde_json::to_string_pretty(&report).unwrap() + "\n").unwrap();
}
