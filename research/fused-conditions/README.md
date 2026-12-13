# Signed replay after branch fusion

Each recipient Type shrinks by 40 ELF bytes. The other four entries keep their original digests.
The compiler at `6c5ba6294` replays short-circuit decisions across
inlined helpers. [The comparison](compare.mjs) checks the ordered
[entry manifest](entries.json) against [the previous study](../authoring-v16/signed/).
EffectFacts and ProofPlan digests agree for every entry. Each node
rejection must bind its own deployment hash. Across deployments the
control label, first failing group and exit code must agree.

Run `node research/fused-conditions/compare.mjs` to compare archived
results. The node runs use different transactions and deployed code.
The per-transaction cycles in each receipt include these differences.

The [receipt](signed.json) covers the original, translated and mixed
deployments. The translated Lock uses the argument-free verifier call.
Each arm committed seven steps after deployment and rejected six
controls. The locked reference contracts and verifier are unchanged.
The independent replay checks all twelve program digests and the
stored transactions. This run measures the compiler change.
The [shared source trial](../shared-layout/signed) has a separate deployment.

## Reproduction

Use a full clone with the [source revision](source.rev) available.
Build `cellc` at [this compiler revision](compiler.rev) in a separate
CellScript checkout. The root compiler pin supplies the existing
Rust test harness and local node utilities. The program under test
is built with the separate compiler. The two pins serve different purposes.

Run these commands from the repository root with Node 22.18 or later
and the repository toolchains. Follow the root instructions to install
the reference build dependencies.

```sh
./scripts/prepare.sh --node
./scripts/upstream.sh
export CELLC=/absolute/path/to/cellc
research/fused-conditions/replay.sh
```

The default mode checks the [receipt hashes](receipts.sha256), rebuilds
the programs, runs independent artifact verification and checks the
archived observations in a disposable source tree. To use an existing
reference build, set `REFERENCE_DIR` to the absolute path of the directory
that supplies `target/reference/`.

For a new local trial, build CKB at [the node pin](../../node/ckb.rev)
as described in [the node driver](../../scripts/node.sh). Set
`CKB_BIN` to its absolute path and append `--fresh` to the replay command.
This starts a private integration chain and checks the new receipts
against the supplied binary. The script prints the output directory.
Fresh keys, deployment identities and transaction hashes may differ.

The archived node was CKB 0.207.0 at `f7fa44367`. The trial checks the
listed paths on a local node. Protocol equivalence, production deployment
and a complete SDK migration remain open.
