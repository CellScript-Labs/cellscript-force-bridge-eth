#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/upstream.sh
cargo fmt --check
cargo build --locked --example cellc
for package in programs/layout programs/lock programs/types; do
  (cd "$package"; ../../target/debug/examples/cellc check --frozen)
done
cargo run --locked
cmp docs/compiler.json target/compiler.json
cargo test --locked --test pair -- --test-threads=1
cmp docs/results.json target/results.json
cmp docs/transport.json target/transport.json
node scripts/summary.mjs
cmp docs/metrics.json target/metrics.json
