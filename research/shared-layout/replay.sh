#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
: "${CELLC:?use the absolute path to cellc at compiler.rev}"
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/shared-layout.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/measure.patch"
ln -s "$repo/.deps" .deps
mkdir -p target/artifacts
ln -s "${REFERENCE_DIR:-$repo/target/reference}" target/reference
cp -R "$lab/source" target/programs
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/shared-layout-build"}
node "$lab/compile.mjs"
for arm in before after; do
  cp target/"$arm"/*.elf target/artifacts/
  cargo test --locked --test pair -- paired --exact | tee test.log
  grep -Fq 'test result: ok. 1 passed' test.log
  cp target/results.json "target/$arm.json"
done
node "$lab/check.mjs"
cmp target/measurements.json "$lab/measurements.json"
