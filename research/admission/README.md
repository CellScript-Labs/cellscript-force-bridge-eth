# Signed composition study

The primary VM study and public receipts use [the published compiler](../../compiler.rev). This experiment uses the separate [research compiler pin](compiler.rev) and [Rust SDK pin](sdk.rev). The [research commit](https://github.com/CellScript-Labs/CellScript/commit/c4a998a866828cec0de1178e6cda8c3317b345a0)
is available in the public history of
[`codex/grand-translation-040`](https://github.com/CellScript-Labs/CellScript/tree/codex/grand-translation-040).
The runner always extracts the exact pin. A second argument can supply
a local SDK checkout. Otherwise the wrapper fetches the pinned SDK.
CI covers the baseline revision.

```bash
git clone --single-branch --branch codex/grand-translation-040 \
  https://github.com/CellScript-Labs/CellScript.git target/research-compiler
./research/admission/replay.sh target/research-compiler
```

The script first runs the [public build](../../scripts/check.sh). It freezes both packages in the integration environment, verifies that ordinary compilation and independently checked compilation emit the same six selected ELFs on the research compiler and runs strict metadata checks. It then creates ordinary and independent TypeScript builder manifests for each entry and verifies the committed chain evidence using [the shared offline verifier](../../node/src/receipts.rs).

Five ELFs differ from the public build. Light is identical. The [second signed deployment](signed.json) has its own transactions, approvals, rebuilt commitments and header proofs. The public compiler's signatures are never copied onto different code. To create fresh local-chain evidence after this build, run `./scripts/node.sh --admission` with a pinned local CKB binary as described in the [main README](../../README.md).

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
