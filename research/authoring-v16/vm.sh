#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
: "${OLD_CELLC:?supply the absolute path to the v14 compiler}"
: "${CELLC:?supply the absolute path to the v16 compiler}"
stage=$(mktemp -d "${TMPDIR:-/tmp}/vm-authoring.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/comparison.patch"
ln -s "$repo/.deps" .deps
mkdir -p target/artifacts
reference=${REFERENCE_DIR:-"$repo/target/reference"}
if [[ -d "$reference" ]]; then ln -s "$reference" target/reference; fi
export ARTIFACT_DIR="$stage/target/current"
node "$lab/verify.mjs"
for tool in bridge light native_recipient recipient simple; do
  cp "$ARTIFACT_DIR/programs_types-$tool.elf" "target/artifacts/$tool.elf"
done
export OLD_ARTIFACT="$stage/target/control.elf"
export NEW_ARTIFACT="$ARTIFACT_DIR/programs_lock-unlock.elf"
"$OLD_CELLC" ./programs/lock --entry-lock unlock --target riscv64-elf --target-profile ckb -o "$OLD_ARTIFACT"
echo "7174a957b8f963a76b1de7038dc7ca4d66d2a80ad3ad3adea91f031d900b73dc  $OLD_ARTIFACT" | sha256sum --check
cargo test --locked --test pair -- authoring_pair --nocapture
cmp "$lab/vm.json" target/authoring.json
