#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/admission
cmp compiler.rev "$lab/compiler.rev"
compiler=$(realpath "${1:?supply a checkout containing the research compiler revision}")
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
if [[ -z ${2:-} ]]; then ./scripts/prepare.sh --sdk; fi
sdk=$(realpath "${2:-.deps/ckb-sdk-rust}")
./scripts/prepare.sh --node
./scripts/check.sh
"$lab/prepare.sh" "$compiler" "$sdk"
cargo fmt --manifest-path "$lab/Cargo.toml" --check
host="$PWD/target/admission-host"
export SDK_CLI="$host/debug/examples/cellc"
CARGO_TARGET_DIR="$host" cargo build --locked --manifest-path "$lab/Cargo.toml" --bins --examples
"$host/debug/force-admission" --build
FORCE_RESEARCH=1 RUN_DIR="$PWD/docs" cargo test --locked --manifest-path node/Cargo.toml receipts::replay_fresh_chain -- --ignored --exact --nocapture | tee target/verify-research.log
grep -Fq 'test result: ok. 1 passed;' target/verify-research.log
"$host/debug/force-admission" --review
cmp "$lab/evidence.json" target/admission-review/evidence.json
