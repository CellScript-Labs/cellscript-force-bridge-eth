#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?supply an absolute path to cellc at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/envelope.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
work=research/shared-layout
cp research/fused-conditions/entries.json research/authoring-v16/
git apply --unidiff-zero --whitespace=error-all "$work/measure.patch"
ln -s "$repo/.deps" .deps
mkdir -p target/artifacts target/admission-review
ln -s "${REFERENCE_DIR:-$repo/target/reference}" target/reference
cp -R "$lab/source" target/programs
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/envelope-cargo"}
node "$work/compile.mjs"
cp target/after/*.elf target/admission-review/
sha256sum --check "$lab/programs.sha256"
for arm in before after; do
  cp target/"$arm"/*.elf target/artifacts/
  cargo test --locked --test pair -- paired --exact | tee test.log
  grep -Fq 'test result: ok. 1 passed' test.log
  cp target/results.json "target/$arm.json"
done
node "$work/check.mjs"
node "$lab/check.mjs"
cmp target/measurements.json "$lab/measurements.json"
