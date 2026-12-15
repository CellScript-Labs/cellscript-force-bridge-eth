// SPDX-License-Identifier: MIT
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
#[path = "support/bridge.rs"]
mod bridge;
#[path = "support/transport.rs"]
mod transport;

use bridge::*;
use cellscript_force_bridge_eth::sha;
use ckb_testtool::builtin::ALWAYS_SUCCESS;
use ckb_testtool::{
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use packed::{CellOutput, OutPoint, Script};
use serde_json::{Value, json};
use std::fs;

const BUDGET: u64 = 100_000_000;

fn binary(name: &str, native: bool) -> Vec<u8> {
    let path = if native {
        format!("target/artifacts/{name}.elf")
    } else {
        let file = match name {
            "unlock" => "eth-bridge-lockscript",
            "light" => "eth-light-client-typescript",
            "bridge" => "eth-bridge-typescript",
            "simple" => "simple-eth-bridge-typescript",
            "recipient" | "native_recipient" => "eth-recipient-typescript",
            "sudt" => "simple_udt",
            _ => panic!("{name}"),
        };
        format!("target/reference/{file}")
    };
    fs::read(path).unwrap()
}
fn script(hash: &[u8], kind: ScriptHashType, args: Vec<u8>) -> Script {
    Script::new_builder()
        .code_hash(packed::Byte32::from_slice(hash).unwrap())
        .hash_type(kind)
        .args(Bytes::from(args).pack())
        .build()
}

fn raw_data(amount: u128, suffix: &[u8]) -> Vec<u8> {
    [amount.to_le_bytes().as_slice(), suffix].concat()
}
fn point(index: u32) -> OutPoint {
    OutPoint::new_builder().tx_hash([0x25; 32]).index(index).build()
}
fn tx_cell(lock: &Script, ty: Option<&Script>, fund: u64) -> CellOutput {
    CellOutput::new_builder().capacity(fund * 100_000_000).lock(lock.clone()).type_(ty.cloned().pack()).build()
}
fn envelope(payload: Vec<u8>, other: bool) -> Vec<u8> {
    let mut w = packed::WitnessArgs::new_builder().lock(Some(Bytes::from(payload)).pack());
    if other {
        w = w.input_type(Some(Bytes::from_static(b"other")).pack()).output_type(Some(Bytes::new()).pack());
    }
    w.build().as_slice().to_vec()
}
struct Fixture {
    ctx: Context,
    tx: TransactionBuilder,
    subject: Script,
    actor: Script,
    entry: &'static str,
    native: bool,
    vm_control: bool,
    bridge: Option<Script>,
}
impl Fixture {
    fn deploy(&mut self, name: &str, native: bool, args: Vec<u8>) -> Script {
        let elf = binary(name, native);
        let hash = ckb_hash::blake2b_256(&elf);
        self.ctx.deploy_cell(elf.into());
        script(&hash, if native { ScriptHashType::Data2 } else { ScriptHashType::Data }, args)
    }
    fn choose(&mut self, args: Vec<u8>) -> Script {
        let mut s = self.deploy(self.entry, self.native, args);
        if self.vm_control {
            s = s.as_builder().hash_type(ScriptHashType::Data2).build();
        }
        self.subject = s.clone();
        s
    }
    fn start(entry: &'static str, native: bool) -> Self {
        let mut ctx = Context::new_with_deterministic_rng();
        let yes = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
        let actor = ctx.build_script_with_hash_type(&yes, ScriptHashType::Data2, Bytes::from_static(b"actor")).unwrap();
        Self {
            ctx,
            tx: TransactionBuilder::default(),
            subject: Script::default(),
            actor,
            entry,
            native,
            vm_control: false,
            bridge: None,
        }
    }
    fn input(&mut self, op: OutPoint, lock: &Script, ty: Option<&Script>, data: Vec<u8>, witness: Vec<u8>) {
        self.ctx.create_cell_with_out_point(op.clone(), tx_cell(lock, ty, 10000), data.into());
        self.tx = self
            .tx
            .clone()
            .input(packed::CellInput::new_builder().previous_output(op).build())
            .witness(Bytes::from(witness).pack());
    }
    fn output(&mut self, lock: &Script, ty: Option<&Script>, data: Vec<u8>) {
        self.tx = self.tx.clone().output(tx_cell(lock, ty, 500)).output_data(Bytes::from(data).pack());
    }
    fn dep(&mut self, p: OutPoint) {
        self.tx = self.tx.clone().cell_dep(packed::CellDep::new_builder().out_point(p).build());
    }
    fn sudt(&mut self, lock: &Script) -> Script {
        self.deploy("sudt", false, lock.calc_script_hash().as_slice().to_vec())
    }
    fn light_or_simple(&mut self, case: &str) {
        let actor = self.actor.clone();
        let first = point(0x01020304);
        let mut args =
            if self.entry == "light" { first.as_slice().to_vec() } else { actor.calc_script_hash().as_slice().to_vec() };
        if case == "wrong_hash" || case == "bad_update_args" {
            args[1] ^= 1;
        }
        if case == "wrong_index" {
            args[35] ^= 1;
        }
        if case == "short" || case == "create_short" {
            args.pop();
        }
        if case == "long" {
            args.push(0);
        }
        let ty = self.choose(args);
        let create = if self.entry == "light" {
            !matches!(case, "update" | "destroy" | "bad_update_args" | "merge")
        } else {
            case.starts_with("create")
        };
        let other = actor.clone().as_builder().args(Bytes::from_static(b"other").pack()).build();
        let late = matches!(case, "authorize_late" | "missing");
        self.input(first, if late { &other } else { &actor }, if create { None } else { Some(&ty) }, vec![], vec![]);
        if case == "merge" || case == "authorize_late" {
            self.input(point(2), &actor, if case == "merge" { Some(&ty) } else { None }, vec![], vec![]);
        }
        self.output(&actor, if case == "destroy" { None } else { Some(&ty) }, vec![1]);
        if case == "duplicate" {
            self.output(&actor, Some(&ty), vec![2]);
        }
    }

    fn recipient(&mut self, case: &str) {
        let actor = self.actor.clone();
        let native_asset = self.native && self.entry == "native_recipient";
        let light = self.deploy("light", native_asset, vec![]);
        let mut arguments = args(light.calc_script_hash().as_slice());
        arguments[20] = 3;
        arguments[39] = 9;
        let lock = self.deploy("unlock", native_asset, arguments.clone());
        let token = self.sudt(&lock);
        let ty = self.choose(vec![]);
        if case == "destroy" {
            self.input(point(1), &actor, Some(&ty), vec![0], vec![]);
            self.output(&actor, None, vec![]);
            return;
        }
        let value = match case {
            "wide" => (1 << 100) + 10,
            "max" | "sum_overflow" => u128::MAX,
            "zero" => 0,
            _ => 100u128,
        };
        let fee = match case {
            "zero" => 0,
            "fee_equal" => value,
            "fee_high" => value + 1,
            "almost" => value - 1,
            _ => 1,
        };
        let mut data = burn_data(lock.code_hash().as_slice(), &arguments, value, fee);
        if case == "short" {
            data.pop();
        }
        if case == "long" {
            data.push(9);
        }
        if case == "other_token" {
            data[20] ^= 1;
        }
        if case == "other_code" {
            data[92] ^= 1;
        }
        let mut incoming = raw_data(if case == "mismatch" { 99 } else { value }, EXTRA);
        if case == "short_sudt" {
            incoming.truncate(15);
        }
        self.input(point(1), &actor, Some(&token), incoming, vec![]);
        if case == "sum_overflow" || case == "split" {
            self.input(point(2), &actor, Some(&token), raw_data(5, &[]), vec![]);
        }
        if case == "unrelated" {
            self.input(point(3), &actor, None, vec![], vec![]);
        }
        self.output(&actor, Some(&ty), data.clone());
        if case == "duplicate" {
            self.output(&actor, Some(&ty), data);
        }
        if case == "split" || case == "growth" {
            self.output(&actor, Some(&token), raw_data(if case == "growth" { 200 } else { 5 }, EXTRA));
        }
    }

    fn bridge_type(&mut self, case: &str) {
        let actor = self.actor.clone();
        let owner = actor.clone().as_builder().args(Bytes::from_static(b"owner").pack()).build();
        let token = self.sudt(&actor);
        let mut args = actor.calc_script_hash().as_slice().to_vec().repeat(2);
        if case == "short_args" || case == "create" {
            args.pop();
        }
        if case == "wrong_actor" {
            args[0] ^= 1;
        }
        if case == "wrong_recipient" {
            args[32] ^= 1;
        }
        let ty = self.choose(args);
        if case == "create" {
            self.input(point(1), &actor, None, vec![], vec![]);
            self.output(&actor, Some(&ty), vec![7]);
            return;
        }
        let manage = case.starts_with("owner");
        let mode = if manage { 255 } else { 0 };
        let mut witness = envelope(lock_payload(mode, &[], &[], &[]), case == "optional");
        if case == "optional_shape" {
            witness[8] = 14;
        }
        if case == "short_witness" {
            witness.pop();
        }
        if case == "bad_vector" {
            witness[41] = 1;
        }
        let fee = match case {
            "no_fee" => 0,
            "high_fee" => 1u128 << 90,
            _ => 8u128,
        };
        let mut data = type_data(owner.as_slice(), fee);
        if case == "bad_data" {
            data[0] ^= 1;
        }
        if case == "wrong_first" {
            self.input(point(0), &actor, None, vec![], vec![]);
        }
        self.input(point(1), &actor, Some(&ty), data.clone(), witness);
        if case == "duplicate_input" {
            self.input(point(2), &actor, Some(&ty), data, vec![]);
        }
        if case == "owner_ok" {
            self.input(point(3), &owner, None, vec![], vec![]);
        }
        if manage {
            self.output(&owner, None, vec![]);
            return;
        }
        self.output(&actor, if case == "missing_token" { None } else { Some(&token) }, raw_data(92, EXTRA));
        if fee != 0 && case != "no_fee_cell" {
            let mut pay = raw_data(if case == "bad_fee" { 9 } else { fee }, EXTRA);
            if case == "fee_short" {
                pay.truncate(15);
            }
            self.output(if case == "bad_owner" { &actor } else { &owner }, Some(&token), pay);
        }
        if case == "extra_token" {
            self.output(&owner, Some(&token), raw_data(1, &[]));
        }
        self.output(&owner, None, vec![]);
    }

    fn lock(&mut self, case: &str) {
        let actor = self.actor.clone();
        let alt = actor.clone().as_builder().args(Bytes::from_static(b"owner").pack()).build();
        let management = case.starts_with("manage");
        let mixed = case == "mixed" || case == "managed_mixed";
        let mut light = self.deploy("light", self.native && !mixed, vec![]);
        if case == "wrong_light" {
            light = light.as_builder().args(Bytes::from_static(b"wrong").pack()).build();
        }
        let mut args = args(light.calc_script_hash().as_slice());
        if case == "wrong_light" {
            args[40] ^= 1;
        }
        if case == "contract" {
            args[0] ^= 1;
        }
        if case == "token" {
            args[20] ^= 1;
        }
        let lock = self.choose(args);
        let token = self.sudt(&lock);
        let mut proof = proof(None);
        if case == "root" {
            proof.data[1] ^= 1;
        }
        if case == "unconfirmed" {
            proof.data[40] = 44;
        }
        if case == "smt" {
            proof.smt[4] ^= 1;
        }
        if case == "receipt_leaf" {
            proof.spv[1465] ^= 1;
        }
        if case == "height_boundary" {
            proof.data[40] = 45;
        }
        if case == "truncated_anchor" {
            proof.data.pop();
        }
        if case == "wrong_proof_size" {
            proof.spv[0] ^= 1;
        }
        if case == "bad_log" {
            proof.spv[24] = 2;
        }
        let recipient = Script::from_slice(&proof.recipient).unwrap();
        let dep = self.ctx.create_cell(tx_cell(&actor, Some(&light), 1000), proof.data.into());
        self.dep(dep);

        if self.native && case != "missing_verifier" && !management {
            let dep = self.ctx.deploy_cell(binary("unlock", false).into());
            self.dep(dep);
        }
        let mode = if management { 3 } else { 0 };
        let mut w = if management {
            envelope(lock_payload(mode, &[], &[], &[]), false)
        } else {
            envelope(
                lock_payload(mode, &proof.spv, if case == "wrong_index" { &[1] } else { &[0] }, &proof.smt),
                case == "optional",
            )
        };
        if case == "manage_bad_envelope" {
            w[20] ^= 1;
        }
        if case == "manage_short" {
            w.truncate(18);
        }
        let mut replay = OutPoint::from_slice(&hex::decode(REPLAY).unwrap()).unwrap();
        if case == "wrong_replay" {
            replay = point(8);
        }
        let mut ty = None;
        let mut data = vec![];
        if mixed || case == "complete" {
            let recipient_hash = recipient.calc_script_hash();
            let args = [lock.calc_script_hash().as_slice(), recipient_hash.as_slice()].concat();
            ty = Some(self.deploy("bridge", self.native && !mixed, args));
            data = type_data(alt.as_slice(), 8);
            self.bridge = ty.clone();
        }
        self.input(replay, &lock, ty.as_ref(), data, w);
        if management {
            if mixed {
                self.input(point(3), &alt, None, vec![], vec![]);
            }
            if case == "manage_mint" {
                self.output(&actor, Some(&token), raw_data(100, &[]));
            } else {
                self.output(&actor, None, vec![]);
            }
            return;
        }
        let send = match case {
            "underpay" => 90,
            "split" => 93,
            _ => 92,
        };
        let charge = match case {
            "wrong_total" => 9,
            "underpay" => 10,
            "split" => 7,
            "duplicate" => 7,
            _ => 8,
        };
        if case == "wrong_owner" {
            self.output(&actor, None, vec![]);
            return;
        }
        let mut value = raw_data(send, EXTRA);
        if case == "extra_mismatch" {
            value[16] ^= 1;
        }
        if case == "short_data" {
            value.truncate(15);
        }
        self.output(if case == "wrong_recipient" { &actor } else { &recipient }, Some(&token), value);
        self.output(&alt, Some(&token), raw_data(charge, EXTRA));
        if case == "duplicate" {
            self.output(&recipient, Some(&token), raw_data(1, EXTRA));
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Profile {
    Reference,
    VmControl,
    Native,
}

fn replay(entry: &'static str, case: &str, profile: Profile) -> Value {
    let native = profile == Profile::Native;
    let mut fixture = Fixture::start(entry, native);
    fixture.vm_control = profile == Profile::VmControl;
    match entry {
        "simple" | "light" => fixture.light_or_simple(case),
        "bridge" => fixture.bridge_type(case),
        "recipient" | "native_recipient" => fixture.recipient(case),
        "unlock" => fixture.lock(case),
        _ => unreachable!(),
    }
    let Fixture { mut ctx, tx, subject, bridge, .. } = fixture;
    let tx: TransactionView = ctx.complete_tx(tx.build());
    let r = ctx.verify_tx(&tx, BUDGET);
    let role = if entry == "unlock" { ScriptGroupType::Lock } else { ScriptGroupType::Type };
    let trace = cost_trace::measure(&ctx, &tx, &subject, role, BUDGET);
    assert_eq!(trace.status, "measured", "{entry}/{case} native={native} {:?} {r:?}", trace.unavailable_reason);
    assert_eq!(trace.stepped_cycles, trace.authoritative_cycles);
    let exit = trace.exit_code.unwrap();
    let v = &trace.vms[0];
    assert_eq!(v.vm_version, if profile == Profile::Reference { 0 } else { 2 });
    assert_eq!(v.program_sha256, sha(&binary(entry, native)));
    if let Some(ty) = bridge {
        let check = cost_trace::measure(&ctx, &tx, &ty, ScriptGroupType::Type, BUDGET);
        assert_eq!(check.exit_code, Some(0), "{entry}/{case} native={native}");
    }
    if exit == 0 && r.is_err() {
        eprintln!("accepted group but failed complete tx {entry}/{case}: {r:?}");
    }
    assert_eq!(exit == 0, r.is_ok(), "{entry}/{case} native={native}");
    if trace.vms.len() > 1 {
        assert_eq!(trace.vms.len(), 2);
        assert_eq!(trace.vms[1].program_sha256, sha(&binary("unlock", false)));
    }
    let touched = trace.vms.iter().map(|v| v.touched_guest_page_bytes).sum::<u64>();
    let stack = trace.vms.iter().map(|v| v.observed_stack_bytes).max().unwrap();
    json!({"exit":exit,"cycles":trace.authoritative_cycles,"total":r.ok(),"vms":trace.vms.len(),"bytes":tx.data().as_slice().len(),
           "parent_stack":v.observed_stack_bytes,"parent_touched":v.touched_guest_page_bytes,"max_vm_stack":stack,"sum_vm_touched":touched,
           "args_sha256":sha(&subject.args().raw_data()),"witness_sha256":sha(tx.data().witnesses().as_slice())})
}

#[test]
fn paired() {
    let scenarios = [
        ("light", "create update merge destroy bad_update_args", "wrong_hash wrong_index short long duplicate"),
        ("simple", "create create_short owner authorize_late merge destroy duplicate", "short long wrong_hash missing"),
        (
            "bridge",
            "create no_fee fee high_fee owner_ok optional",
            "short_args wrong_actor wrong_recipient bad_data bad_vector optional_shape short_witness duplicate_input owner_missing wrong_first missing_token no_fee_cell bad_fee bad_owner fee_short extra_token",
        ),
        (
            "recipient",
            "burn split wide max almost unrelated destroy",
            "fee_equal fee_high zero short long short_sudt sum_overflow other_token other_code mismatch duplicate growth",
        ),
        ("native_recipient", "burn split wide almost", "fee_equal other_token other_code mismatch"),
        (
            "unlock",
            "mint complete mixed optional split manage managed_mixed height_boundary",
            "wrong_replay unconfirmed underpay truncated_anchor wrong_owner root smt receipt_leaf wrong_index wrong_light contract token wrong_total extra_mismatch duplicate short_data wrong_recipient wrong_proof_size bad_log manage_mint manage_bad_envelope manage_short",
        ),
    ];
    let mut rows = vec![];
    for (entry, accept, reject) in scenarios {
        for (expected, list) in [(true, accept), (false, reject)] {
            for case in list.split_whitespace() {
                let reference = replay(entry, case, Profile::Reference);
                let control = replay(entry, case, Profile::VmControl);
                let native = replay(entry, case, Profile::Native);
                assert_eq!(reference["exit"], control["exit"]);
                assert_eq!(reference["witness_sha256"], control["witness_sha256"]);
                eprintln!(
                    "{entry}/{case} {} vs {} expected={expected} cycles {} vs {}",
                    reference["exit"], native["exit"], reference["cycles"], native["cycles"]
                );
                assert_eq!(reference["exit"] == 0, expected, "{entry}/{case} reference");
                assert_eq!(native["exit"] == 0, expected, "{entry}/{case} native");
                assert_eq!(reference["exit"], native["exit"], "{entry}/{case}");
                assert_eq!(reference["witness_sha256"], native["witness_sha256"]);
                rows.push(json!({"entry":entry,"case":case,"reference":reference,"rust_data2":control,"native":native}));
            }
        }
    }
    assert_eq!(rows.len(), 100);
    let absent = replay("unlock", "missing_verifier", Profile::Native);
    assert_ne!(absent["exit"], 0);
    assert_eq!(absent["vms"], 1);
    let all = json!({"paired":rows,"missing_verifier":absent});
    fs::write("target/results.json", serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
}
