// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript::{CompileEntryScope, CompileOptions, CompilerDiagnostics, ExecutableSurfacePolicy};
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

pub fn sha(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn compile(src: &str, name: &str, dir: &Utf8Path, diagnostics: CompilerDiagnostics) -> Value {
    let lock = name == "unlock";
    fs::create_dir_all(dir).unwrap();
    let elf = dir.join(format!("{name}.elf"));
    let program = cellscript::compile_path_with_executable_surface_policy(
        src,
        CompileOptions {
            diagnostics,
            target: Some("riscv64-elf".into()),
            target_profile: Some("ckb".into()),
            ..Default::default()
        },
        Some(if lock { CompileEntryScope::Lock(name.into()) } else { CompileEntryScope::Action(name.into()) }),
        ExecutableSurfacePolicy::DenyFailClosed,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    program.validate().unwrap();
    program.write_to_path(&elf).unwrap();
    let meta = program.default_metadata_path(&elf);
    program.write_metadata_to_path(&meta).unwrap();
    let (record, map) = program.write_verified_artifact_sidecars(&elf).unwrap().unwrap();
    let checked = check_bundle(
        &fs::read(&elf).unwrap(),
        &fs::read(&meta).unwrap(),
        &fs::read(record).unwrap(),
        &fs::read(map).unwrap(),
        &CheckerBudgets::default(),
    )
    .unwrap();
    assert!(!checked.semantic_equivalence_claimed);
    let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    let plan = &program.metadata.runtime.proof_plan;
    assert!(!plan.is_empty());
    let external = plan.iter().filter(|p| p.status == "trusted-external").count();
    assert_eq!(external, usize::from(lock));
    for p in plan {
        assert_eq!(p.codegen_coverage_status, "covered");
        if p.category == "failure-abi" {
            assert!(p.on_chain_checked);
            assert_eq!(p.status, "checked");
            let module = if lock { "settlement::SettlementError" } else { "types::BridgeError" };
            assert_eq!(p.feature, format!("force_bridge::{module}::Rejected"));
        } else {
            assert!(p.status == "trusted-external" || (p.status == "ckb-runtime" && p.on_chain_checked));
        }
    }
    let metadata = serde_json::to_value(&program.metadata).unwrap();
    let verifier = &metadata["runtime"]["trusted_external_verifiers"][0];
    let entries = if lock { &metadata["locks"] } else { &metadata["actions"] };
    let action = entries.as_array().unwrap().iter().find(|item| item["name"] == name).unwrap();
    let effects = &action["effects"];
    assert!(effects.is_object(), "{action}");
    if lock {
        assert_eq!(verifier["scope"], "helper:authenticate");
        assert_eq!(verifier["compiler_proves_internal_semantics"], false);
        assert_eq!(verifier["operation"], "spawn-wait");
        assert_eq!(verifier["adapter"], "no-args-v1");
        assert_eq!(effects["process_ops"], json!(["spawn", "wait"]));
    }
    let source = fs::read(format!("{src}/src/main.cell")).unwrap();
    json!({
        "compiler": include_str!("../compiler.rev").trim(),
        "upstream": include_str!("../upstream.rev").trim(),
        "source_sha256":sha(&source),
        "elf_sha256":sha(&program.artifact_bytes), "elf_bytes":program.artifact_bytes.len(),
        "strict_issues":strict.issue_count,
        "proof_records":plan.len(),
        "covered_runtime_features": plan.iter().map(|p| &p.feature).collect::<Vec<_>>(),
        "checker": {
            "version":checked.checker_version,
            "binding":checked.binding_verification,
            "structural":checked.structural_verification,
            "lowering_record":checked.lowering_record_verification,
            "typed_semantics":checked.typed_semantics_verification,
            "ckb_vm_evidence":checked.ckb_vm_evidence,
            "chain_evidence":checked.chain_evidence,
        },
        "proof_plan_sha256":sha(&serde_json::to_vec(plan).unwrap()),
        "effects":effects,
        "trusted_verifier":verifier,
        "semantic_equivalence_claimed":checked.semantic_equivalence_claimed,
    })
}
