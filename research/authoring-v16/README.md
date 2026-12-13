# Edition 2027 authoring migration

This directory freezes a separate comparison for force-bridge-eth. The original checkout and its signed history remain available at [the control revision](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/536ce94fe95c0f9882987787e0fee2773763099f). The source in this directory targets authoring v16.

The bridge lock invokes the transaction-reading child through the status-only, zero-argument adapter. Its verifier hash stays fixed. The paired run checks the parent arguments, witness, transaction length, VM count and exit code. This does not generalize to children that consume argv.

## Build evidence

The control uses compiler [`281689b63`](https://github.com/CellScript-Labs/CellScript/commit/281689b635185c3b939cc960f8def00fcff739cb) and the candidate uses [`18c3c0e67`](https://github.com/CellScript-Labs/CellScript/commit/18c3c0e67ca2eb4b05842046881e6c5d0d23927c). Both use the CKB profile and RISC-V ELF output. The comparison selected each action or lock explicitly, denied fail-closed executable features, checked strict ProofPlan soundness and ran the standalone artifact checker. The candidate covers 194 ProofPlan records with zero strict issues. EffectFacts matched for every selected entry. 5 of 6 ELF digests matched.

| Source | Entry | Control bytes | Candidate bytes | ProofPlan records | Identical ELF |
| --- | --- | ---: | ---: | ---: | --- |
| `programs/lock` | lock `unlock` | 24032 | 23312 | 91 | no |
| `programs/types` | action `light` | 3360 | 3360 | 12 | yes |
| `programs/types` | action `simple` | 2376 | 2376 | 12 | yes |
| `programs/types` | action `bridge` | 16720 | 16720 | 43 | yes |
| `programs/types` | action `recipient` | 15656 | 15656 | 18 | yes |
| `programs/types` | action `native_recipient` | 15656 | 15656 | 18 | yes |

The [entry records](entries.json) include SHA-256 digests of the ELF, the selected structured effects and the runtime proof list. The latter two use compact JSON with sorted object keys. A missing proof list hashes as JSON null. Frame rows give the symbol and declared frame size in bytes. They cannot establish peak stack usage.

## Reproduction

Build the compiler at the exact commit in [compiler.rev](compiler.rev) with its pinned Rust toolchain and the required sibling CKB SDK checkout. Run these commands from this directory with Node 22 and an absolute path to the resulting binary.

```sh
export CELLC=/absolute/path/to/target/debug/cellc
node verify.mjs
```

The replay checks the candidate ELF digests, entry effects, proof digests and counts, metadata and interface versions, and independent artifact verification. Use [source.rev](source.rev) for the control checkout and the same entry coordinates with the control compiler. The strict issue counts in the archive come from the native compiler API. The CLI replay checks the emitted proof records and their digests.

## Paired VM execution

31 paired VM cases retained every exit code. Total group cycles changed by -0.06%. The largest observed stack changed from 7472 to 7472 bytes.

| Build | Sum of group cycles | Sum of instructions | Maximum observed stack, bytes | Maximum touched parent bytes |
| --- | ---: | ---: | ---: | ---: |
| Control | 13369948 | 6242385 | 7472 | 36864 |
| Candidate | 13361587 | 6240891 | 7472 | 36864 |

The sums include both success and rejection cases, without weighting. Touched pages include code, arguments and VM buffers. The [raw observations](vm.json) retain case identities and individual measurements. Different code hashes may also change transaction or witness bytes. No universal cost bound follows from this sample.

Run the original repository check procedure to prepare dependencies and any reference binaries. Set `OLD_CELLC` to the absolute path of the control compiler, keep `CELLC` set to the candidate and run `./vm.sh`. The script applies the [measurement changes](comparison.patch) only to an isolated archive and compares every observation with the frozen file. The source revision must be available in the local Git history.

## Evidence boundary

These checks cover only the listed entries and fixtures. A new package interface, claim contract, sidecar or compiler pin requires independent review even when the ELF matches. Resolve transaction OutPoints, read and write sets, and application identities before scheduling. Missing evidence requires serial execution. Production equivalence and deployment approval remain open.

## Signed node follow-up

[Local deployment and receipt replay](signed/) cover a separate run with the measured programs. The earlier VM comparison retains its original scope.
