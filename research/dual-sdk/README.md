# Signed transactions under both SDK modes

All six translated entries reproduce their signed deployment bytes.
Both modes reconstruct seven native and seven mixed transactions
from seed through destruction. The two mint transactions contain
3,611 and 3,574 bytes respectively. Each original-only transaction
retains its refusal at the empty native artifact boundary. The
external verifier remains part of the original trust boundary.

[Developer and Architect results](evidence.json) use the same
[compiler revision](compiler.rev) for both direct and frozen builds.
Developer mode uses the locked source. Architect mode checks the ELF,
metadata, lowering record and source map independently. For each admitted
case the driver checks the complete signed transaction after Recipe
projection. External execution is outside the admission check.

## Reproduce

Use Node 22.18 or newer and the pinned Rust toolchain.
Prepare the reference binaries as in the [signed run](../fused-conditions/).
Set `REFERENCE_DIR` to reuse its target directory from another location.
Set `CELLC` to an absolute path built at [compiler.rev](compiler.rev).
The arguments are local Git clones with that commit and the
[pinned CKB SDK](../admission/sdk.rev).

```sh
research/dual-sdk/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The script extracts [source.rev](source.rev) in a temporary directory.
It checks the [signed receipts](../fused-conditions/), stages
dependency-free package locks regenerated with `cellc lock` and runs
the [Rust driver](../admission/src/main.rs) against that archive.
[The binding check](binding.mjs) compares each selected ELF, ProofPlan
and EffectFacts digest with the [entry manifest](../fused-conditions/entries.json).
It runs the generated tests directly against each TypeScript builder
and requires the whole report to match. The replay uses saved signatures
and does not submit transactions.
