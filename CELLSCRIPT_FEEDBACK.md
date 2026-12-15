# CellScript feedback register

## Witness and Script arguments · #149, #150 and #155

The [v17 comparison](research/checked-bytes-v17/) uses one Mint header for both groups and projects replay transaction hash and index separately. The Light Client checks the Type argument width before reading the first input OutPoint. The candidate keeps the original no-argument verifier. The default build now records [all 100 costs and exits](docs/results.json). FB-02 is resolved on these fixtures. The separate candidate SDK study remains scoped to its own pin.

## Authoring v16 · Migration evidence

31 paired VM cases retained every exit code. Total group cycles changed by -0.06%. The largest observed stack changed from 7472 to 7472 bytes. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

FB-01 through FB-07 below describe the [original comparison](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/7a1d271f77882626b7a6b845ee737478604e04c2/CELLSCRIPT_FEEDBACK.md). The [previous public](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/7a1d271f77882626b7a6b845ee737478604e04c2/compiler.rev) and [research](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/7a1d271f77882626b7a6b845ee737478604e04c2/research/admission/compiler.rev) pins apply to those rows. Later entries identify their own pins.

## FB-01 · P1 · Parameterless external verifier entry

**Reproduce** by following `authenticate` in [the Lock](programs/lock/src/main.cell) and selecting `unlock/complete`. The original Lock reads its witness from the transaction and ignores argv. The available trusted hex4 adapter uses four nonempty arguments. The current call supplies four one-byte zero values and pins the complete Lock by its CKB data hash.

A protocol-independent adapter for a no-argv verifier could eliminate the filler payload. It should retain pre-call identity checks, the explicit trust boundary and rejection on either a syscall failure or a nonzero child exit. The native Lock costs 1,467,794 cycles for this mint versus 1,265,058 for the same Rust program selected under Data2. This gap includes duplicate settlement logic and process startup. The isolated price of argv encoding is unknown. A proof-only verifier would be a separate upstream artifact with its own review and hash.

## FB-02 · P1 · Failure identity and verifier propagation

**Reproduce** with `unlock/root`, `unlock/smt`, `unlock/receipt_leaf`, `recipient/sum_overflow`, `bridge/wrong_first` and `bridge/fee_short`. Rust returns −1 for all 63 negative cases. The native exits are 5 for 55 cases, 1 for three child rejections, 3 for three short reads, 44 for one missing Type and 49 for one checked overflow. The missing-verifier control separately exits 5 without spawning.

Every sampled failure remains a rejection. The functional acceptance criterion permits these differences. A legacy SDK seeking stable error identities needs explicit mapping of implicit reads, arithmetic and verifier exits. Preserve the distinction between child refusal and VM execution failure. This is evidence for [Failure ABI #143](https://github.com/CellScript-Labs/CellScript/issues/143), with no request for a protocol-specific numbering rule.

## FB-03 · P1 · Stack cost of packed data and multiword checks

**Reproduce** by comparing both recipient actions in [the Type package](programs/types/src/main.cell) with their Rust Data2 controls. The maximum observed stack grows from 3,104 to 7,760 bytes despite the executable shrinking from 58,288 to 16,128 bytes. The bridge Type grows from 3,168 to 6,288 stack bytes. The Lock parent reaches 8,560 bytes. This is a cross-implementation performance gap. The data do not establish a regression between compiler revisions.

A useful next experiment would vary inlining and scratch-slot reuse in isolation on the same compiler and same fixtures. Report peak stack and any new bounds checks beside code size. Keep the fully checked u128 sums, packed Script bytes and script hashes unchanged.

## FB-04 · P2 · Reusing historical byte layouts

**Reproduce** by comparing the identical `envelope`, `payload`, `word` and token helpers in the two packages. The implementation uses checked source-specific byte views, manual Molecule offsets and a fixed packed structure for the 125-byte owner preimage. Both groups read the same WitnessArgs field. The summary script asserts the shared helper text remains equal.

The authoring cost is repeated offset and boundary logic. A reusable validated view that retains the source and offsets across helper calls would be useful. Evaluate this on an explicit length-prefixed field, a second optional field and a large receipt payload. Preserve the physical witness and independent read contracts. No universal witness writer or schema inference is needed for this case. Related design discussion is [#144](https://github.com/CellScript-Labs/CellScript/issues/144).

## FB-05 · P1 · Deployment identity across compilers

**Reproduce** with [the dual-mode study](research/admission/README.md). The same package sources produce different ELF digests on five of six entries. For example, `unlock` moves from 24,992 to 24,272 bytes and `recipient` from 16,128 to 15,800. Light keeps its hash. The research receipts use a separate deployment and new signatures.

A release comparison should surface downstream script arguments, sUDT owner changes and dependent light identities before a migration. A code-size improvement may create a distinct asset namespace. Changing a hash in an already signed transaction is invalid. This is a migration tooling request. The two deployments each pass their own replay checks.

## FB-06 · P2 · External-only transaction reporting

**Reproduce** from the seven original-only steps in [the admission report](research/admission/evidence.json). Both assurance paths require at least one native artifact. All seven old-only steps succeed on the local node and are rejected at the bundle entry gate. All 14 mixed and native steps are admitted and materialize exactly. The mint Recipe binds a native Lock and Type to the same physical input without a writer conflict.

Keep the assurance boundary. Report external-only transport separately from artifact admission so that successful legacy execution is visible. No standalone checker false positive was observed.

## Tooling control outside CellScript

[The host study](docs/METHOD.md) distinguishes a pinned fixture identity from old Cargo path-dependent artifact identity. Both were reproducible in Rust-only builds. They are excluded from CellScript defect counts. The archived [historical replay](scripts/historical.sh) checks 3/7 and 7/7 separately.

## FB-07 · P3 · Host compiler deprecation

Run `./scripts/replay-signed.sh` with the pinned node lockfile. The compiler at `src/cli/commands.rs:1402` emits a deprecated `GenericArray::as_slice` warning in a digest comparison. The host build and tests still pass. This also appears in Unique Cell and Combine Lock. Replace the deprecated access with a borrowed slice while preserving the digest comparison and verify on all three consumers.

## 0.40 deployment identity · High for deployed clients · b52e7e278

Run [the signed comparison](research/current/) against the previous admission study. Rebuilding the same source changes the identity of 6 programs. Keep the old dependencies available to spend existing Cells. A fresh deployment needs its own builders and signatures. Each assurance mode rebuilt 14 signed transactions exactly. The 6 ELF files shrank in total by 504 bytes. The measured effects, proof counts and admission outcomes agree. No in-place migration is claimed.

**Reproduction tooling, resolved.** A clean admission replay failed during Cargo metadata loading because the formatting check ran before the path dependencies were extracted. The replay now prepares both locked sources first. All formatting and transaction checks remain enabled.

## FB-04 follow-up at edd3b139e

The [shared layout package](research/shared-layout/README.md) replaces
the two copies of the token and envelope functions. A witness-specific
prefix check preserves both groups' EffectFacts. All 100 exit codes and
the missing-verifier control matched the previous CellScript arm.
The bridge Type and settlement Lock still have measurable overhead,
and the four changed code digests require fresh deployment review.

## Compiler 6c5ba6294 · checked branch fusion

Each recipient Type shrinks by 40 ELF bytes. The other four entries keep their original digests.
The [new signed study](research/fused-conditions/) reproduces the
earlier proof and effect digests, with 22 commits including setup and
18 matching refusals. Changed ELFs require fresh deployment identities
and signatures. Retain the separate program and receipt manifests.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.

## FB-04 follow-up at ac132ff69

The [group witness replay](research/checked-envelope/) keeps both validators
on a single layout dependency. Reusing the validated end and folding literal
width guards removed the previous per-case regressions on the 100 matched
inputs. The negative verifier control, a fresh isolated deployment and both
SDK policies were replayed. This result applies to the staged group parser.
The general field selector still has a wider read set.

## FB-01 and FB-04 · Resolved in the default packages on 3a591203b

Run `./scripts/check.sh` and inspect `unlock/complete`, then run
`./scripts/replay-signed.sh`. Both groups import the shared layout.
The verifier uses no arguments. Its identity remains pinned. The
complete mint Lock ran two VMs in 1,466,841 cycles. Omitting the
dependency rejected the mint. Management ran one VM in 20,608 cycles.
All native exits and witness digests matched the previous default.
The [new deployment](docs/signed.json) was signed afresh.

## FB-08 · P2 · Bridge Type code and page growth

With [this compiler](compiler.rev), compare `bridge/fee` and the
[aggregate](docs/metrics.json) with the [previous build](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/7a1d271f77882626b7a6b845ee737478604e04c2/docs/metrics.json).
The Type used 17,088 ELF bytes instead of 16,728, and touched up to 32,768
bytes instead of 28,672. The fee path fell from 49,192 to 49,160 cycles.
Its peak stack fell from 6,288 to 4,304 bytes. Measure code layout
and conditional lowering on the same pin before attributing page growth
to any individual source change. FB-02 remains open for upstream error codes.

## FB-07 · Resolved on 3a591203b

With the same node lockfile, [the digest comparison](https://github.com/CellScript-Labs/CellScript/commit/3a591203b1dd66e632439035bbca6881fe8bfe58)
uses the digest bytes directly. The deprecation warning disappeared.
The compiler's raw LS-IDL digest test and both archived node tests passed.
The six signed ELFs remained byte-identical to the f25049d76 builds.
