# Reusing a group witness without rereading its lock boundary

The [layout package](source/layout/src/main.cell) owns one bridge envelope
for the Lock and Type. Its [WitnessArgs module](source/layout/src/checked.cell)
uses the first witness of the executing group. The caller loads the size,
checks the header and minimum width, reads the end once and checks both
neighbor fields before inspecting the bridge payload. These checks depend
on that order and the same group. A declared end alone proves nothing.
The bridge still maps malformed envelopes to its original failure path.

Both arms use [ac132ff69](https://github.com/CellScript-Labs/CellScript/commit/ac132ff69e653141452082db392a29cff7a1a8dc).
The [direct source](../authoring-v16/source) inlines the layout in two
packages. The new arm shares the package by path. The previous
[shared-layout experiment](../shared-layout/) checked a minimum width and
read the end again. The compiler can now fold the two literal guards and
place successive checks in evaluation order.

## Matched execution

[All 100 cases](measurements.json) preserved transaction length, Script
args, witness digests, VM counts and exits. The translated programs accepted
37 cases and rejected 63. Both arms also rejected an absent verifier with
exit 5 and no child. The verifier remains the original hash-bound program,
invoked with no arguments. The checks include the upstream and Rust data2
results for each case. They establish behavior only for these fixtures.

| Group | Cases | Total group cycles before / after | Instructions before / after | Peak parent stack bytes | ELF bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bridge Type | 22 | 624,791 / 623,089 | 208,434 / 207,744 | 4,192 / 4,176 | 16,720 / 16,664 |
| Settlement Lock | 30 | 13,263,915 / 13,261,148 | 6,204,513 / 6,203,382 | 4,160 / 4,160 | 23,312 / 23,264 |

Every Bridge Type case saved 17–100 cycles and 3–42 instructions. Every
Settlement Lock case saved 12–95 cycles and 0–39 instructions. The remaining
48 cases retained their costs. No case increased observed stack, page use
or ELF bytes. Peak stack including the verifier remained 7,472 bytes.
The [per-case check](check.mjs) enforces these ceilings on top of the
original identity checks. Only light and simple retained exact ELF hashes.
All four changed identities require deployment review. The 79 changed
transaction hashes include both recipient entries.

## Signed transactions and admission

A [fresh deployment](signed.json) on an isolated CKB 0.207.0 chain ran
seven steps and six negative controls in each of three configurations.
All 21 transitions committed. All 18 controls failed as expected. The
[SDK replay](evidence.json) admitted the 14 native and mixed steps under
both Developer and Architect policies, with identical signed bytes. Both
policies refused all seven original-only projections because they contain
no native artifact. The six [selected entries](entries.json) preserve
EffectFacts and verifier declarations across the source comparison.
Each SDK verifies the same 194 ProofPlan records. The external child and
the synthetic header fixture retain the limits of the earlier studies.

## Reproduction

Use a full clone, Node 22.18 or newer and the repository's Rust toolchain.
Prepare the original binaries with the [repository instructions](../../README.md).
Use an absolute path to cellc at [compiler.rev](compiler.rev). The root
compiler pin supplies the node harness utilities only. The SDK arguments
are local clones containing the selected compiler and [SDK](../admission/sdk.rev).
All scripts stage the exact [source checkout](source.rev) in a temporary
directory and use the reference binaries in target/reference.

```sh
export CELLC=/absolute/path/to/cellc
research/checked-envelope/replay.sh
research/checked-envelope/signed.sh
research/checked-envelope/sdk.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The first command after setup checks 12 artifacts and both measurement arms.
The second replays the signed receipts in the VM. The third checks each
locked package against its exact ELF, generated TypeScript builders and
Rust admission report. To generate new isolated transactions, set CKB_BIN
to the [pinned node](../../node/ckb.rev) and run signed.sh with --fresh.
Fresh keys and transaction hashes will differ.
