# Signed deployment on CellScript 0.40

Each native and mixed run covers seed, create, update, mint, burn, manage and destroy. The seven upstream-only operations stay outside native admission. This measurement covers the CKB-side script groups and the proof fixtures supplied to them.

[Compiler b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) changes deployment identity compared with the [previous run](../admission/). The [new receipts](signed.json) use fresh signatures and outpoints on the pinned local node. Each Developer and Architect reconstruction must reproduce the packed bytes of its own signed transaction. Both modes agree across 21 steps. They admit 14 each and decline 7 external-only steps.

## Same source and different deployment

| Program | Previous ELF bytes | Current ELF bytes | Difference | ProofPlan records |
| --- | ---: | ---: | ---: | ---: |
| bridge | 16720 | 16720 | 0 | 43 |
| light | 3432 | 3360 | -72 | 12 |
| native_recipient | 15800 | 15656 | -144 | 18 |
| recipient | 15800 | 15656 | -144 | 18 |
| simple | 2376 | 2376 | 0 | 12 |
| unlock | 24272 | 24128 | -144 | 91 |

The [comparison](comparison.json) pins the previous SDK, network, source identities, effects, proof counts, admission outcomes and transaction lengths. Both versions have zero strict issues in this study. The [full ledger](evidence.json) records deployment and transaction identities. Recompilation can alter a data hash and future spend requirements. These measurements do not authorize a replacement of deployed Cells or establish a cycle improvement.

## Replay

Start from a full Git clone with the [normal prerequisites](../../README.md) and Node 22.18 or later. Run `./research/current/replay.sh` from the root. It extracts [the translation revision](translation.rev) into a temporary directory, checks the old and new ledgers, installs the new pin and receipts there and runs the admission suite with dependency extraction moved before the Cargo formatting check. The old evidence stays intact. The suite uses a separate SDK checkout when `CKB_SDK_REPO` is an absolute path to a local Git repository. Set `CELLSCRIPT_REPO` to a checkout containing the pinned commit to reuse local compiler objects.
