// SPDX-License-Identifier: MIT
//! Measure a clean execution first. A second replay observes the pinned
//! node's SPAWN and WAIT ABI. Observer loads never enter page measurements.
use super::*;
use ckb_vm::{
    CoreMachine, Memory,
    registers::{A0, A1, A2, A3, A4, A7},
};
use std::{cell::RefCell, rc::Rc};

const SPAWN: u64 = 2601;
const WAIT: u64 = 2602;

#[derive(Default)]
struct Calls {
    spawn: Option<(u64, u64)>,   // CellDep index and process ID address
    waiting: Option<(u64, u64)>, // Child ID and exit byte address
    status: Option<u8>,
}

fn costs(vm: &cost_trace::VmTrace) -> Value {
    json!({
        "sha256":vm.program_sha256,
        "instructions":vm.instructions.values().sum::<u64>(),
        "instruction_cycles":vm.pcs.values().map(|pc|pc.instruction_cycles).sum::<u64>(),
        "synchronous_syscall_cycles":vm.pcs.values().map(|pc|pc.synchronous_syscall_cycles).sum::<u64>(),
        "syscalls":vm.syscalls.values().sum::<u64>(),
        "stack":vm.observed_stack_bytes,"pages_bytes":vm.touched_guest_page_bytes
    })
}

fn inspect(case: &str, expected: &Value) -> Value {
    let mut fixture = Fixture::start("unlock", true);
    fixture.lock(case);
    let Fixture { mut ctx, tx, subject, .. } = fixture;
    let tx = ctx.complete_tx(tx.build());
    let run = || cost_trace::measure(&ctx, &tx, &subject, ScriptGroupType::Lock, BUDGET);
    let clean = run();
    assert_eq!(clean.status, "measured");
    assert_eq!(clean.vms[0].program_sha256, sha(&binary("unlock", true)));
    assert_eq!(json!(clean.authoritative_cycles), expected["cycles"]);
    assert_eq!(json!(clean.exit_code), expected["exit"]);
    assert_eq!(json!(clean.vms.len()), expected["vms"]);
    let calls = Rc::new(RefCell::new(Calls::default()));
    let captured = calls.clone();
    let observed = cost_trace::with_root_observer(
        Box::new(move |vm, pc| {
            let mut log = captured.borrow_mut();
            let regs: [u64; 32] = vm.registers().try_into().unwrap();
            if let Some((_, out)) = log.waiting
                && log.status.is_none()
            {
                assert_eq!(regs[A0], 0, "WAIT failed");
                log.status = Some(vm.memory_mut().load8(&out).unwrap() as u8);
            }
            if !matches!(regs[A7], SPAWN | WAIT) || vm.memory_mut().load32(&pc).unwrap() != 0x73 {
                return;
            }
            if regs[A7] == SPAWN {
                assert!(log.spawn.is_none());
                assert_eq!([regs[A1], regs[A2], regs[A3]], [3, 0, 0], "whole CellDep data");
                let params = regs[A4];
                let mut word = |offset| vm.memory_mut().load64(&(params + offset)).unwrap();
                assert_eq!([word(0), word(8), word(24)], [0, 0, 0], "argc, argv, inherited fds");
                log.spawn = Some((regs[A0], word(16)));
            } else {
                assert!(log.waiting.is_none());
                let (_, pid) = log.spawn.expect("WAIT before SPAWN");
                assert_eq!(vm.memory_mut().load64(&pid).unwrap(), regs[A0]);
                log.waiting = Some((regs[A0], regs[A1]));
            }
        }),
        run,
    );
    assert_eq!(observed.status, "measured");
    assert_eq!(observed.stepped_cycles, clean.authoritative_cycles);
    assert_eq!(observed.exit_code, clean.exit_code);
    let log = calls.borrow();
    let child = clean.vms.get(1);
    let transport = if let Some(child) = child {
        let (index, _) = log.spawn.unwrap();
        let dep = tx.cell_deps().get(index as usize).unwrap();
        let (_, data) = ctx.get_cell(&dep.out_point()).unwrap();
        assert_eq!(child.program_sha256, sha(&binary("unlock", false)));
        assert_eq!(child.program_sha256, sha(&data));
        assert_eq!(log.waiting.unwrap().0, child.vm_id);
        assert_eq!(log.status.unwrap() == 0, clean.exit_code == Some(0));
        json!({"dep":index,"argc":0,"argv":0,"inherited_fds":0,"exit_byte":log.status,"child":costs(child)})
    } else {
        assert!(log.spawn.is_none() && log.waiting.is_none() && log.status.is_none());
        Value::Null
    };
    json!({"case":case,"exit":clean.exit_code,"cycles":clean.authoritative_cycles,
        "scheduler_and_loading":clean.scheduler_and_loading_cycles,"parent":costs(&clean.vms[0]),"transport":transport})
}

#[test]
fn verifier_transport() {
    let ledger: Value = serde_json::from_slice(&fs::read("docs/results.json").unwrap()).unwrap();
    let mut cases = Vec::new();
    for row in ledger["paired"].as_array().unwrap().iter().filter(|r| r["entry"] == "unlock") {
        cases.push(inspect(row["case"].as_str().unwrap(), &row["native"]));
    }
    cases.push(inspect("missing_verifier", &ledger["missing_verifier"]));
    assert_eq!(cases.len(), 31);
    let spawned: Vec<_> = cases.iter().filter(|r| !r["transport"].is_null()).collect();
    assert_eq!(spawned.len(), 9);
    assert_eq!(spawned.iter().filter(|r| r["exit"] == 0).count(), 6);
    fs::write("target/transport.json", serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
}
