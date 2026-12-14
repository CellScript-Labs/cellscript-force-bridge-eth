# Signed composition study

The default build and both assurance modes use the [same compiler](../../compiler.rev).
Run the following commands from the root. A checkout of [the SDK](sdk.rev)
and a checkout of the compiler are extracted at their recorded revisions.

```sh
./scripts/prepare.sh --node --sdk
./research/admission/replay.sh .deps/cellscript .deps/ckb-sdk-rust
```

The driver checks all three packages and the six selected programs.
It includes the shared layout and its source hashes, requires ordinary
and independently checked compilation to match the public ELF for every
entry and generates both TypeScript builders. It reconstructs the
[public signed deployment](../../docs/signed.json) with the
[offline verifier](../../node/src/receipts.rs) before admitting the
signed bytes. To generate fresh local evidence after this build, run
`./scripts/node.sh --admission` with the pinned CKB binary.

The [previous two-pin study](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/7a1d271f77882626b7a6b845ee737478604e04c2/research/admission/) includes its
separate receipts and exact source revision. The [earlier compiler
comparison](../current/) uses that archived build procedure.

## What admission establishes

The [Rust driver](src/main.rs) reconstructs every signed input from a preceding transaction, restores deployment data by digest, derives all Cell commitments, witnesses and dependency order, and selects native groups by exact role and code identity. A Recipe root owns the physical inputs and outputs. Each matched action or Lock binds a port of that root through `slot_action`. The bridge Type and Lock can bind the same input. They see the same canonical `WitnessArgs.lock` payload and neither reserves that field as its exclusive writer.

| Path | Signed transactions | Admitted in both modes | Native group appearances |
| --- | ---: | ---: | ---: |
| Original | 7 | 0 | 0 |
| Native | 7 | 7 | 11 |
| Mixed | 7 | 7 | 7 |

The original-only cases have no CellScript artifact and both checkers report the expected minimum-artifact error. All seven executed successfully on the node. The mixed path uses an original Light Type, original bridge Lock and original sUDT alongside CellScript policies. Their behavior remains subject to CKB validation. Admission covers the selected native groups.

The Developer path checks a compiled-source bundle and its compiled Recipe projection. The Architect path checks the artifact, metadata, lowering record, source map and closed Recipe bindings. In both paths the adapter must rebuild exactly the original signed transaction bytes, transaction hash, script identities, network and fee. Negative tests change the Recipe script, cross the assurance modes, change one mint witness field under a stale commitment and swap the light commitment with the next dependency. See the [frozen results](evidence.json).

A valid builder manifest and a matching transaction do not establish the truth of a synthetic Ethereum event. The test obtains that assertion from the pinned verifier and a local synthetic light root. Neither admission mode certifies Ethereum consensus, key custody, production deployment or general protocol equivalence.
