#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?supply the CellScript checkout containing compiler.rev}")
sdk=$(realpath "${2:?supply a ckb-sdk-rust checkout containing v5.1.0}")
mkdir -p "$repo/target"
trial=$(mktemp -d "$repo/target/checked-bytes.XXXXXXXX")
printf 'Pair evidence in %s\n' "$trial"
stage="$trial/work"
mkdir -p "$stage"/{host,compiler,after}
trap 'rm -r -- "$stage"' EXIT
mkdir "$stage/ckb-sdk-rust"
git -C "$sdk" archive 1fbf3d4c9b35ef90bdb9e6621a8d26edde6325ce | tar -xf - -C "$stage/ckb-sdk-rust"
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -xf - -C "$stage/compiler"
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -xf - -C "$stage/host"
cp -r "$stage/host/programs" "$stage/after/"
cp -r "$lab/programs/." "$stage/after/programs/"
cmp "$lab/programs/layout/src/checked.cell" "$stage/compiler/examples/checked-bytes/checked.cell"
export CARGO_TARGET_DIR="$repo/target/checked-bytes-compiler"
(cd "$stage/compiler" && cargo build --locked -p cellscript --bin cellc)
for package in layout lock types; do
    (cd "$stage/after/programs/$package" && "$CARGO_TARGET_DIR/debug/cellc" lock)
done
node "$lab/compile.mjs" "$CARGO_TARGET_DIR/debug/cellc" "$stage/host" "$stage/after" "$trial"
cp -r "$stage/after/programs" "$trial/sources"
cd "$stage/host"
mkdir -p .deps target/artifacts
ln -s "$repo/.deps/upstream" .deps/upstream
test "$(git -C .deps/upstream rev-parse HEAD)" = "$(cat upstream.rev)"
ln -s "$stage/compiler" .deps/cellscript
ln -s "${REFERENCE_DIR:-$repo/target/reference}" target/reference
ln -s "$trial/before" target/before
git apply --unidiff-zero --whitespace=error-all "$lab/measure.patch"
git apply --unidiff-zero --whitespace=error-all "$lab/status.patch"
cp "$lab/status.rs" tests/support/status.rs
export CARGO_TARGET_DIR="$repo/target/checked-bytes-host"
for series in data2 fixed; do
    unset FIXED_IDENTITIES
    if [[ $series = fixed ]]; then export FIXED_IDENTITIES=1; fi
    for side in before after; do
        cp "$trial/$side/"*.elf target/artifacts/
        cargo test --locked --test pair -- paired --exact | tee "$trial/$series-$side.log"
        grep -Fq 'test result: ok. 1 passed' "$trial/$series-$side.log"
        cp target/results.json "$trial/$series-$side.json"
        export STATUS_METADATA="$trial/$side/unlock/independent.elf.meta.json"
        cargo test --locked --test pair -- transport::verifier_transport --exact | tee "$trial/$series-$side-transport.log"
        grep -Fq 'test result: ok. 1 passed' "$trial/$series-$side-transport.log"
        cp target/transport.json "$trial/$series-$side-transport.json"
    done
done
node --experimental-strip-types "$lab/status.mjs" "$trial" target/reference/eth-bridge-lockscript
node "$lab/compare.mjs" "$trial"
