// SPDX-License-Identifier: MIT
//! Bind the independent child observations to the parent's SPAWN and WAIT.
use crate::cost_trace::ChildEvent;
use cellscript::verifier_status::{ProcessEvent, StatusOutcome, StatusReview, review_status_verifier};
use cellscript::witness_payload::{WitnessBytesOwner, WitnessBytesViewType, bounded_witness};
use ckb_testtool::ckb_types::{core::TransactionView, packed::WitnessArgs, prelude::*};
use serde_json::{Value, json};

// This fixture spends the selected Lock at physical input zero. Retain
// only the position, length and digest of each selected byte string.
pub(super) fn witness(tx: &TransactionView, case: &str) -> Value {
    use WitnessBytesOwner::{Entry, Lock, OutputType, Raw};
    let slots = tx.witnesses().into_iter().map(|w| w.raw_data()).collect::<Vec<_>>();
    let parsed = WitnessArgs::from_slice(&slots[0]);
    assert_eq!(parsed.is_err(), case == "manage_short");
    let mut record = json!({});
    for owner in [Raw, Lock, Entry, OutputType] {
        let selected = bounded_witness(&slots, 0, WitnessBytesViewType { owner, maximum: 65_536 });
        if owner != Raw && parsed.is_err() {
            let error = selected.unwrap_err();
            assert_eq!(error.name(), "witness-malformed");
            record[owner.as_str()] = json!({"error":error.name()});
            continue;
        }
        let expected = match owner {
            Raw => Some(slots[0].clone()),
            Lock => parsed.as_ref().unwrap().lock().to_opt().map(|b| b.raw_data()),
            Entry => parsed.as_ref().unwrap().input_type().to_opt().map(|b| b.raw_data()),
            OutputType => parsed.as_ref().unwrap().output_type().to_opt().map(|b| b.raw_data()),
        };
        record[owner.as_str()] = if let Some(bytes) = expected {
            let field = selected.unwrap();
            assert_eq!(field.bytes, bytes.as_ref());
            assert_eq!(field.bytes.as_ptr(), slots[0][field.offset..].as_ptr());
            json!({"offset":field.offset,"length":field.bytes.len(),"sha256":crate::sha(field.bytes)})
        } else {
            let error = selected.unwrap_err();
            assert_eq!(error.name(), "witness-field-absent");
            json!({"error":error.name()})
        };
    }
    record
}

#[derive(Default)]
pub(super) struct Child {
    loaded: Option<(u64, Vec<u8>)>,
    exit: Option<i8>,
}

impl Child {
    pub(super) fn empty(&self) -> bool {
        self.loaded.is_none() && self.exit.is_none()
    }

    pub(super) fn observe(&mut self, event: ChildEvent<'_>) {
        match event {
            ChildEvent::Load { vm, program, argv } => {
                assert!(self.empty() && vm != 0);
                assert!(argv.is_empty(), "the verifier must receive no arguments");
                self.loaded = Some((vm, program.to_vec()));
            }
            ChildEvent::Exit { vm, status } => {
                assert_eq!(self.loaded.as_ref().map(|(pid, _)| *pid), Some(vm));
                assert!(self.exit.replace(status).is_none());
            }
        }
    }

    pub(super) fn review(&self, pid: u64, dep: &[u8], child_exit: i8, parent: i8) -> serde_json::Value {
        let (loaded_pid, program) = self.loaded.as_ref().unwrap();
        assert_eq!(*loaded_pid, pid);
        assert_eq!(program.as_slice(), dep);
        assert_eq!(self.exit, Some(child_exit));
        let path = std::env::var_os("STATUS_METADATA").unwrap();
        let metadata = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let event = ProcessEvent::Waited { child_exit };
        let review: StatusReview<'_> = review_status_verifier(&metadata, "eth-proof", program, &[], event).unwrap();
        assert_eq!(review.binding.scope, "helper:authenticate");
        assert!(review.argv.is_empty());
        let expected = if child_exit == 0 {
            assert_eq!(parent, 0);
            StatusOutcome::Resumed
        } else {
            assert_eq!(parent, 1);
            StatusOutcome::ChildRejection { child_exit, parent_exit: 1, protocol: None }
        };
        assert_eq!(review.outcome, expected);
        serde_json::to_value(review).unwrap()
    }
}
