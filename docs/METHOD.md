# Scope and measurements

## Historical reconstruction

The [upstream repository](https://github.com/nervosnetwork/force-bridge-eth/tree/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts) added [bridge tests in December 2020](https://github.com/nervosnetwork/force-bridge-eth/commit/084505e55bcff89d79007b15447f48aac68ecd14), [tiny-header relay support](https://github.com/nervosnetwork/force-bridge-eth/commit/50e4e17a5f19ead114bcd7eb7e3878f9e322b0c2) and [the optimized simple Type in February 2021](https://github.com/nervosnetwork/force-bridge-eth/commit/7352fb4d89fc67f78937166553fb582be74f4174). The selected April 2021 commit includes these changes. This experiment targets its five CKB guests and devnet constants.

The [build](../scripts/upstream.sh) extracts a clean archive, uses Rust 1.97.1 to vendor the locked dependencies and builds the release guests with the nightly-2020-10-22 toolchain and RISC-V IMAC target. A standalone workspace marker in each disposable guest manifest keeps Cargo 1.49 from reading the enclosing 2024 manifest. No guest source or Cargo.lock is edited. The scripts use checksum-pinned Zig 0.14.1 for the guest C toolchain. The build applies the [Capsule 0.2.3 release flags](https://github.com/nervosnetwork/capsule/blob/v0.2.3/src/recipe/rust.rs) and the [pinned binary patcher](../patcher.rev). Without the standard postprocessing step, the old CKB-VM runner stopped all seven cases with InvalidPermission.

Rust path remapping alone left four different ELF hashes in a second build directory. The [rustc wrapper](../scripts/guest-rustc) freezes the original crate disambiguators for local path crates. This preserves file naming decisions owned by Cargo while removing this remaining path dependency from code generation. Both directories produced matching [five executables and one devnet sUDT](../scripts/guest.sha256). These are source-derived executable references. There is no claim of byte identity with a lost historical Capsule image.

The [host replay](../scripts/historical.sh) compiles the original tests crate and original lock with a private OpenSSL 1.1.1w host build and C++ standard headers required for older RocksDB on newer systems. It runs the unmodified test archive first. Both passes use identical reference ELF bytes.

| Original tests | Unmodified | Rebound Light hash |
| --- | ---: | ---: |
| Recipient | 3/3 | 3/3 |
| Bridge | 0/4 | 4/4 |
| Total | 3/7 | 7/7 |

The four original bridge cases reach the same light-client hash assertion at `eth-bridge-lockscript-lib/src/actions.rs:197`. The [fixture](https://github.com/nervosnetwork/force-bridge-eth/blob/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts/tests/src/bridge.rs) assumes script hash `349e418fa7f8c24bc8f25f49dd3cf61c8bd2cb88dd1e19ad70d075952b9b8fdf`. The compiled Data Light script with empty arguments hashes to `3f899ee67e5ad2f3ecd8587ca07290cf18aa6e74fc484a50528e77b3ee1a3abd`. The second run changes just that fixture constant. Inspect `target/{host.log,adapted.log,fixture.diff}`. The original Lock case uses an always-success Type. Our independent suite additionally exercises a real bridge Type in the same transaction.

## Execution and accounting

[The paired driver](../tests/pair.rs) uses ckb-testtool 1.1.1, ckb-script 1.1.0 and ckb-vm 0.24.14 with a deterministic context and a 100,000,000-cycle script budget. Each semantic case runs three times. The main baseline selects the original Rust ELF with Data. The VM control selects that exact same ELF with Data2. The native column uses a separately compiled Data2 ELF. Changing the selected script updates its dependent identities. External sUDT remains the pinned Data program. Witness vector bytes are identical in every triplet. The extra native-recipient profile translates the represented owner to Data2 and compares with the original Data-owner policy. It is an asset migration comparison.

The driver checks numeric exits against Rust for every pair and requires agreement between full script verification and the selected group's decision. It checks the exact binary hash on each observed VM generation, replays the scheduler for nonzero exits and compares stepped cycles with authoritative cycle counts. `total` is available only for successful transactions. A measured rejection includes the reference's panic path. The verifier rejects missing proof code in an additional native-only test. The public VM fixtures use synthetic reachable and intentionally invalid states. Node evidence covers actual funding and liveness.

| Selected entry and case | Accept / reject | Rust Data cycles | Rust Data2 cycles | Native Data2 cycles | Rust / native ELF bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Light creation | 5 / 5 | 141,937 | 141,924 | 10,221 | 33,712 / 3,184 |
| Simple delayed owner | 7 / 4 | 132,491 | 132,484 | 8,028 | 33,712 / 2,256 |
| Bridge fee | 6 / 16 | 242,276 | 242,196 | 35,772 | 50,096 / 17,008 |
| Recipient burn | 7 / 12 | 233,212 | 233,118 | 32,343 | 58,288 / 15,664 |
| Data2-owner burn | 4 / 4 | 233,212 | 233,118 | 32,343 | 58,288 / 15,664 |
| Lock mint with bridge Type | 8 / 22 | 1,266,373 | 1,265,058 | 1,457,639 | 136,112 / 22,416 |

Counts span all cases for each entry. Cycle values show the named case. See [all rows](results.json) and [per-entry totals](metrics.json). The Lock's management case costs 163,073 / 163,045 / 20,079 cycles without spawning. Verified mint costs include the child. In `complete`, the entire transaction costs 1,630,410 Rust versus 1,503,882 native cycles, even though the Lock itself is slower. Transaction size rises from 3,291 to 3,328 bytes because the proof program needs another dependency.

| Entry | Peak observed stack B, Rust / native | Maximum sum of touched page B, Rust / native |
| --- | ---: | ---: |
| Light | 2,800 / 1,808 | 573,440 / 12,288 |
| Simple | 2,560 / 560 | 573,440 / 12,288 |
| Bridge | 3,168 / 4,208 | 589,824 / 32,768 |
| Either recipient profile | 3,104 / 4,528 | 598,016 / 28,672 |
| Lock | 7,472 / 7,472 | 679,936 / 716,800 |

Stack is the largest entry-SP displacement observed after argv setup in any individual guest. The page metric sums touched guest pages across VM generations for one invocation, then takes the maximum across fixtures. Parent-only mint touches 36,864 bytes. Page coverage includes the guest image and mapped memory. No peak host RSS, simultaneous resident memory or independent heap high-water claim is made. Both Rust VM profiles have the same maxima in these samples.

A code Cell with empty Lock args and no Type occupies ELF bytes plus 41 CKB. The five original programs total 311,920 bytes. All six native ELFs total 76,192 bytes, plus 136,112 bytes for the shared proof process. A fresh deployment of those seven programs needs 212,591 CKB before sUDT. A reusable compatible proof Cell avoids redeployment. Both paths also depend on the same 1,696-byte sUDT. Actual node trials use 100 CKB of headroom per code Cell and deploy all variants together for testing.

The original 20 core files total 1,092 nonblank lines and 40,738 bytes across five entry wrappers and five sets of lib, actions and adapter files. The three CellScript packages contain 766 nonblank lines and 32,582 bytes. Counts include comments and count the common layout and its checked witness helpers once. They exclude tests, generated schemas, common helper crates, the still-required Ethereum proof implementation, SDKs and build tooling. These are scoped maintenance measures, with no inference about total development effort.

## Shared witness and external process

The [original guest](https://github.com/nervosnetwork/force-bridge-eth/blob/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts/contracts/eth-bridge-lockscript/src/main.rs)
uses the [entry macro](https://github.com/nervosnetwork/force-bridge-eth/blob/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts/contracts-helper/src/entry.rs)
to call a function with no arguments. The [verifier](https://github.com/nervosnetwork/force-bridge-eth/blob/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts/lib/eth-bridge-lockscript-lib/src/lib.rs)
loads the input witness. Both translated groups now use the same
[envelope parser](../programs/layout/src/main.cell). The Lock binds
the original code hash and calls it through the status-only
[no-argument adapter](../programs/lock/Cell.toml). The child must
return zero. The management path never calls this child.

The [comparison](migration.json) checks both Rust profiles against the
[prior default](https://github.com/CellScript-Labs/cellscript-force-bridge-eth/tree/565bc685a34027bdb69127c5aacd279d39fdaa22/docs).
Across 100 cases, transaction sizes, VM counts, witness digests and verdicts
are unchanged. The 63 rejected cases now return −1, including the three
failed child proofs. Missing proof code still returns 5 in its own deployment
control. A runtime failure while evaluating a read retains its runtime exit.

The new Light Script hash changes the translated Lock arguments in 28
cases. Only `mixed` and `managed_mixed` use the historical Light Script.
Run `node scripts/compare-default.mjs` in a full clone to reproduce the ledger.

## Measuring the verifier transport

The [transport test](../tests/support/transport.rs) replays every
translated Lock case and the missing-dependency control. It checks the
[SPAWN](https://github.com/nervosnetwork/ckb/blob/f7fa4436737756f97a24e254f22c13a36316ecea/script/src/syscalls/spawn.rs#L48-L91)
arguments, the selected CellDep bytes and the hash of the program actually
loaded. It compares the process ID written by SPAWN with the target of
[WAIT](https://github.com/nervosnetwork/ckb/blob/f7fa4436737756f97a24e254f22c13a36316ecea/script/src/syscalls/wait.rs#L33-L49)
and the child VM ID. It reads the returned exit byte on resumption.
The 31 [records](transport.json) show six successes and three child
rejections with byte 255. The other 22 paths launched no child.

For the complete mint, the native Lock group consumed 1,457,639 cycles.

| Component | Instructions | Instruction cycles | Synchronous syscall cycles | Syscalls |
| --- | ---: | ---: | ---: | ---: |
| Parent | 33,087 | 84,726 | 102,319 | 48 |
| Child | 668,333 | 1,231,731 | 820 | 13 |

Scheduling and loading account for the remaining 38,043 cycles. Each
resource measurement comes from a clean run. The separately instrumented
run must reproduce the same group exit and cycles. Its inspection reads
are excluded from touched pages. The child still authenticates the
proof and repeats settlement work. The parent totals include local
settlement, so these figures do not isolate the cost of encoding argv.

## Authorization and evidence boundaries

* The Light Type protects the first input OutPoint at creation and output cardinality. The selected Lock authenticates subsequent updates. The simple Type scans input Lock hashes. Both use ordinary CKB script execution.
* Management requires the original serialized owner Lock to be represented among the inputs. The native Type uses the CKB digest of those bytes and compares input Lock hashes. This relies on hash collision resistance. The bridge Lock separately forbids associated sUDT outputs. On mint, the Type binds input zero, token identity, recipient, fee position and uniqueness. A zero fee removes the fee output requirement.
* The native Lock parses the exact outer encoding and selected legacy RLP and ABI coordinates. It checks contract, token, replay OutPoint, light Type and height, u128 totals, recipient payment and extra data. It always invokes the complete original Lock on a successful mint path. The child repeats settlement checks and authenticates the sparse-Merkle header commitment and Ethereum receipt trie. ABI width and canonical proof checks rely on the child. No unverified caller-provided boolean bypass exists. The devnet confirmation depth is zero. These fixtures describe the pinned historical event layout.
* The recipient actions use checked u128 sums for the exact associated sUDT, preserve its amount prefix semantics and require the burned difference to equal the receipt amount with a strictly smaller fee. Deletion has no group output. Mixed transactions keep the old Data owner and a historical Light identity within the trial. No new contract authorizes spending under another script hash.
* The [fixture builder](../tests/support/bridge.rs) reconstructs upstream receipt zero, header 45, the one-leaf receipt proof and the 100-leaf height commitment. Fresh local trials substitute a new 73-byte recipient Lock and the mined 36-byte replay OutPoint. They recompute the Keccak receipt root, header hash, sparse tree and proof. A signed update installs that synthetic root. The test trusts this local update and never consults Ethereum.
* The [node harness](../node/src/main.rs) sends ordinary transactions to an isolated integration node. Each trial signs bootstrap, bridge creation, light update plus simple spend, mint, burn, management and receipt destruction. Rejections cover an unsigned bootstrap, stale Light ID, invalid header path, excessive mint, incorrect burn and wrong owner. The [offline verifier](../node/src/receipts.rs) reconstructs genesis and deployed code, recovers signatures, checks header commitments and prevouts, rejects repeated spends, reconstructs proof and asset values, and measures every successful group plus the relevant rejecting group. It does not independently replay chain consensus, funding history or Ethereum finality. Fresh local runs are the liveness test.
* The checker and ProofPlan evidence are separate from the VM and node records. ProofPlan assigns one trusted-external record to the proof call. EffectFacts describe context reads and process operations. They do not prove cross-chain truth, conservation or semantic equivalence. All equivalence claims remain limited to the tested cases.
