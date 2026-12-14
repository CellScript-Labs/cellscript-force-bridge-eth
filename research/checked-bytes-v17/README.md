# Force Bridge wire projections on Authoring v17

**Pending execution.** The [candidate](programs/) overlays the [pinned
application](source.rev) in a disposable directory. The existing default
packages and deployment reports remain unchanged.

* [Layout](programs/layout/src/main.cell) checks the lock interval and
  both neighboring optional fields before projecting the 20-byte prefix
  and the 21-byte Mint header. The mode and proof offsets are checked
  in the original order. The three Bytes fields still require their
  length prefixes. Lock and Type read their own group witnesses.
* [Light and Bridge Types](programs/types/src/main.cell) read arguments
  relative to their payload. A Light creation checks the 36-byte extent,
  compares the transaction hash, then compares the four little-endian
  index bytes in wire order. Updates retain their original rules.
* [Settlement Lock](programs/lock/src/main.cell) projects the replay
  OutPoint from the Ethereum event payload. A separate absolute input
  search checks that identity. The original no-argument verifier still
  owns proof validation. The projection alone grants no authority.

## Reproduction

Use a full checkout with the reference build from `scripts/upstream.sh`,
Node 22, TypeScript and a CellScript checkout containing [compiler.rev](compiler.rev).
Run `./research/checked-bytes-v17/replay.sh /path/to/CellScript`. The
script archives the source and compiler, refreshes only the candidate
locks and writes the trial directory name before starting.

The [compiler driver](compile.mjs) compares six entries in both assurance
modes. It checks source validation, proof records, effect summaries,
external verifier declarations and generated SDKs. The [fixture](measure.patch)
records executed program digests, packed transactions, resolved inputs,
stack, page use, instructions, cycles and ECALL counts for each VM.

The [comparison](compare.mjs) includes 100 paths and a separate missing
verifier case in each series. Data2 reports the effects of changing the
program identity. For the fixed series each native program gets the same
synthetic Type and OutPoint across isolated VM contexts. In the native
recipient burn, the asset commits to a Data2 Lock. The two runs use the
same control Lock as that unexecuted identifier. The recipient program
itself is selected independently on each side. All fixed cases require
identical transaction bytes, resolved inputs, Script hash and child VM
cost records. The Rust programs retain their original identities.

Review cost.json and the individual observations before migration.
These synthetic states have no deployment or upgrade semantics.
