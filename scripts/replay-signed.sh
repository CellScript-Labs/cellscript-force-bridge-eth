#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR FORCE_RESEARCH
./scripts/prepare.sh --node
if [[ ! -f target/artifacts/unlock.elf ]]; then
  echo "Run scripts/check.sh first." >&2
  exit 1
fi
cargo fmt --manifest-path node/Cargo.toml --check
cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1 | tee target/replay-public.log
grep -Fq 'test result: ok. 2 passed; 0 failed; 1 ignored;' target/replay-public.log
