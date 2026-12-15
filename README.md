# Force Bridge ETH in CellScript

The default v17 programs share a typed Mint header and replay OutPoint. They check Script identities through the [layout package](programs/layout/src/main.cell). Business failures use named errors with the original signed exit. The [SDK study](research/checked-bytes-v17/) has its own scope.

[Earlier signed replay on 0.40](research/checked-v17/) covers 6 entries and 200 proof records in each admission mode. Both modes passed 53 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

**[0.40 deployment](research/admission/)** · The two assurance modes rebuilt the same 14 signed transactions. The [shared layout](programs/layout/src/main.cell) checks the original witness. The Lock invokes the pinned Ethereum verifier without arguments.

Independent research in the CellScript Grand Translation Programme. The reference is [Nervos Network's Force Bridge ETH](https://github.com/nervosnetwork/force-bridge-eth/tree/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675) at [a9ec7ce](upstream.rev), dated 23 April 2021. The original project is copyright (c) 2020 Wenchao Hu and contributors, [MIT](licenses/force-bridge-eth-MIT.txt). The nested Ethereum proof library carries its own [GPL v3 text](licenses/eth-spv-lib-GPL-3.0.txt). New code is [MIT](LICENSE). See [authors and license boundaries](NOTICE.md).

**Status** · All five CKB entrypoints have executable implementations. Native minting still requires the separately built original Lock for Ethereum proof authentication. The evidence covers devnet fixtures and isolated CKB nodes. This is a research implementation without a production equivalence claim.

## Maintainer Invitation

We warmly invite the original authors and maintainers of Force Bridge ETH to review and claim this independent implementation. We are willing to grant maintenance access, hand over long-term responsibility and, with mutual agreement, help transfer this repository to the original team's GitHub organization.

## What runs

[The Type package](programs/types/src/main.cell) exports five individually selected actions. [The Lock package](programs/lock/src/main.cell) exports one Lock. The extra recipient action supports a separate asset namespace.

| Original entry | Native selection | Responsibility |
| --- | --- | --- |
| eth-light-client-typescript | `light` | Bind the first input OutPoint on creation and cap group outputs at one |
| simple-eth-bridge-typescript | `simple` | Check the designated owner Lock hash among the inputs on spend |
| eth-bridge-typescript | `bridge` | Check the owner or bind input zero, designated recipient, optional fee and output uniqueness |
| eth-bridge-lockscript | `unlock` | Enforce management or settle an authenticated event, including replay resistance, asset identity, totals and recipient data |
| eth-recipient-typescript | `recipient` | Derive the legacy Data owner and enforce the exact burn and fee bound |
| Same policy with a new bridge Lock | `native_recipient` | Derive the Data2 owner at compile time for the new asset |

Each script gets its own ELF. Both mint groups can read the same physical `WitnessArgs.lock` containing a Molecule `MintTokenWitness`. They take no synthetic action parameters. A bridge using the historical Lock with a new Type can keep the legacy asset identity and the old proof format. Changing the bridge Lock, its arguments or the referenced light Type changes the sUDT owner hash. Existing live Cells retain their original spending scripts. No automatic asset conversion is claimed.

The tests use the devnet sUDT supplied by upstream. Historical scripts use Data and the CellScript deployments use Data2. Test-only Rust Data2 controls separate the selected script's VM version from the language comparison.

## Evidence

* [100 paired cases](docs/results.json) agree on 37 accepts and 63 rejects. A third run of each case uses the identical Rust ELF in Data2 mode. All 63 rejection codes now equal the upstream exit of −1. A separate native-only control rejects minting without the external proof process.
* [Compiler evidence](docs/compiler.json) includes effect summaries, 237 ProofPlan records, zero strict issues and independent structural and typed checks. The mint verifier is an explicit trusted-external boundary.
* [31 Lock traces](docs/transport.json) record the parent, verifier and scheduler separately. All nine SPAWN calls passed zero arguments. Six returned success and three rejected invalid proofs.
* [The upstream test study](docs/METHOD.md) preserves 3/7 unmodified outcomes. Updating only one historical Light script hash in a disposable fixture gives 7/7, with the original contract code unchanged.
* [Signed node evidence](docs/signed.json) covers 21 committed signed transactions after deployment and 18 rejected dry runs. Three paths exercise original, native and mixed contracts. Each path mints 100 units from a synthetic event, assigns 92 to the recipient and 8 to the fee owner, then burns 90 and returns 2. The proof commits to the actual local replay OutPoint and recipient.
* [Dual admission](research/admission/README.md) records the previous default deployment. Both adapters reconstruct all 14 native and mixed transactions byte for byte. Seven original-only transactions serve as external-only controls.
* [Measurements](docs/METHOD.md), [machine-readable metrics](docs/metrics.json) and [CellScript feedback](CELLSCRIPT_FEEDBACK.md) include the external proof cost, per-entry stack and page usage and the limits of each check.

## Reproduce

Use x86-64 Linux with Git, Bash, curl, GNU utilities, tar, xz, build-essential, LLVM/Clang with libclang, pkg-config, OpenSSL development headers, Node.js and rustup. The historical host run also uses Perl. Commands below run at repository root. Initial preparation fetches the pinned dependencies.

```bash
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy
./scripts/check.sh
./scripts/replay-signed.sh
./research/admission/replay.sh .deps/cellscript
./scripts/historical.sh
```

The first command after toolchain setup builds the original scripts and the CellScript ELFs, checks all three frozen packages and compares every VM row and compiler record with the published evidence. The second replays the archived signed transactions and rejection controls offline after fetching the pinned CKB source. The third replays both assurance modes on the archived deployment. The fourth rebuilds the original host tests and checks both fixture outcomes. CI runs the host study in its own job.

For a fresh node trial, supply an executable built from [the node pin](node/ckb.rev) using `CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh`. Without that variable the script builds the pinned CKB source with Rust 1.95.0. It launches a disposable integration chain, generates ephemeral signing keys in memory, verifies the resulting receipts and prints the evidence directory. Repeated runs generate new wallet and transaction identities. No public RPC or account is used. See [the research replay](research/admission/README.md) for the additional compiler and SDK prerequisites.

The Ethereum-side Solidity contracts, relayers, consensus and finality, actual Ethereum headers, wallet support, deployed addresses and end-to-end redemption are outside this study. Neither the source-derived Rust hashes nor the devnet policies represent a current production deployment.
