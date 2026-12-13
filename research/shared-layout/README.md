# One layout package for the Lock and Type validators

Both the [settlement Lock](source/lock/src/main.cell) and the
[Type entries](source/types/src/main.cell) depend on [force_layout](source/layout/src/main.cell)
by path. The package owns the token identification, amount, word,
length-prefixed payload and envelope functions. The shared code uses
[the checked byte module](source/layout/src/checked.cell) at
[compiler.rev](compiler.rev). No helper text synchronization is required.

`lock_covers(source::group_input_view(0), 33)` validates the complete
WitnessArgs table, including its optional neighbors. Both groups still
use their own first group witness. The next reads use the original packed
offsets and validate the bridge-specific fields in the existing order.
Authentication remains a separate, hash-bound upstream process with no
arguments. The compiler makes no claim about that verifier's internals.

## Reproduction

Prepare the repository's pinned dependencies and original programs with
[the repository instructions](../../README.md). Use Node 22 and the pinned
compiler. Set `CELLC` to its absolute path and run `./replay.sh`.
`REFERENCE_DIR` may select a separate copy of the same reference binaries.
The script extracts [source.rev](source.rev), stages the three packages,
and independently verifies 12 artifacts. The [test patch](measure.patch)
fixes the fixture's light-client dependency OutPoint for deterministic
transaction comparisons and records executed instructions and hashes.
The replay checks both upstream arms, then compares the complete
[measurement record](measurements.json).

## Results

The paired VM suite preserved 37 accepts and 63 rejections, all group
exit codes across the two CellScript arms, transaction lengths, Script
args and witness digests. Both missing-verifier controls returned 5 before
starting a child. Nine Lock cases invoked the pinned verifier. The fixture
checks its program digest. All six selected EffectFacts and verifier
declarations agree with the previous source. All strict plan checks passed.
The bridge Type went from 43 to 46 plan records and the Lock from 91 to 94.

| Group | Cases | Summed cycles before / after | Summed instructions before / after | Parent stack bytes | ELF bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bridge Type | 22 | 624,791 / 624,861 | 208,434 / 207,443 | 4,192 / 4,320 | 16,720 / 17,112 |
| Settlement Lock | 30 | 13,263,915 / 13,267,067 | 6,204,513 / 6,205,162 | 4,160 / 4,192 | 23,312 / 23,584 |

The largest cycle increases were 127 and 112 respectively. The Type
touched one additional 4 KiB page. The Lock retained the same page count.
The other four entries retained their group costs and sizes. The two
recipient digests changed. Only light and simple retained their ELF
digests and all 21 transaction digests. The other 79 transaction digests
changed. Fresh deployment and signing review is required. The per-case
zero overhead target remains open.

An earlier trial used the general range selector. Its conservative effects
included group-input Cell data and Type Script reads. Restricting the
envelope to the witness-specific predicate preserved the original read
set. The comparison covers local VM behavior only.

## Signed node follow-up

[Local deployment and receipt replay](signed/) cover a separate run with the measured programs. The earlier VM comparison retains its original scope.
