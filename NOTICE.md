# Attribution and licenses

## Original protocol

[Nervos Network's Force Bridge ETH](https://github.com/nervosnetwork/force-bridge-eth/tree/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675) is copyright (c) 2020 Wenchao Hu. Its [MIT notice](licenses/force-bridge-eth-MIT.txt) applies to the original project subject to component-level terms. History under `ckb-contracts` also credits JacobDenver007, LeonLi000, huwenchao, mkxbl and 方平. The MIT test corpus supplies the historical receipt and the devnet simple UDT. Fixture bytes and outputs in the signed evidence derive in part from those tests.

Leon is the author named by the upstream [eth-spv-lib manifest](https://github.com/nervosnetwork/force-bridge-eth/blob/a9ec7ceeae1fdc9cc20afe23aa758ea3a0a80675/ckb-contracts/eth-spv-lib/Cargo.toml). That directory includes its own [GPL v3 text](licenses/eth-spv-lib-GPL-3.0.txt). The original Rust bridge Lock uses this library. The unchanged original sources are fetched separately at [upstream.rev](upstream.rev). The local build creates reference executables under ignored directories. This repository distributes hashes, transaction evidence and reproduction instructions. Embedded deployment data for all code Cells is replaced by its SHA-256 digest. No upstream executable or proof library source is vendored or relicensed.

The CellScript mint path invokes the original Lock as an external program. Anyone distributing a build should review all upstream terms, including those of the proof library and linked dependencies. This research repository makes no licensing determination about a downstream package.

## Independent work

The [wire study](research/checked-bytes-v17/) uses the [CellScript checked byte module](https://github.com/CellScript-Labs/CellScript/blob/ecdb980f6aa275bb1df6ba03a6d614eec483c67f/examples/checked-bytes/checked.cell) under the [CellScript MIT notice](licenses/cellscript-MIT.txt).

The new CellScript implementation, fixtures, analysis and tooling are copyright (c) 2026 CellScript Grand Translation Programme contributors, [MIT](LICENSE). The test and node harnesses adapt our MIT [iCKB work](https://github.com/CellScript-Labs/cellscript-ickb/tree/0e3752b427ab0ba7dfaaf666e76940922efb5813), [Unique Cell](https://github.com/CellScript-Labs/cellscript-unique-cell) and [Combine Lock](https://github.com/CellScript-Labs/cellscript-combine-lock) tooling. Preserve attribution and both upstream notices during handover.

The project uses pinned [CellScript](https://github.com/CellScript-Labs/CellScript/tree/3a591203b1dd66e632439035bbca6881fe8bfe58) tools and CKB-VM observation support, the [Capsule release recipe](https://github.com/nervosnetwork/capsule/blob/v0.2.3/src/recipe/rust.rs), [CKB binary patcher](https://github.com/nervosnetwork/ckb-binary-patcher/tree/b9489de4b3b9d59bc29bce945279bc6f28413113), CKB testtool, CKB node and SDK. Cargo lockfiles record the remaining build dependencies. External tools and their dependencies retain their original terms.

The [checked witness helpers](programs/layout/src/checked.cell) adapt three functions from [CellScript checked bytes](https://github.com/CellScript-Labs/CellScript/blob/3a591203b1dd66e632439035bbca6881fe8bfe58/examples/checked-bytes/checked.cell), copyright 2026 CellScript Core Team, under the [MIT license](licenses/cellscript-MIT.txt).
