#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
current=$root/research/current
mkdir -p target
work=$(mktemp -d "$root/target/repin.XXXXXXXX")
echo "Isolated replay in $work"
compiler=${CELLSCRIPT_REPO:-"$work/compiler.git"}
if [[ -z ${CELLSCRIPT_REPO:-} ]]; then
  git init -q --bare "$compiler"
  git -C "$compiler" fetch --no-tags --depth=1 https://github.com/CellScript-Labs/CellScript.git "$(cat "$current/compiler.rev")"
fi
compiler=$(realpath "$compiler")
baseline=$(cat "$current/translation.rev")
git cat-file -e "$baseline^{commit}" || { echo 'Use a full Git clone.' >&2; exit 1; }
mkdir "$work/project"
git archive "$baseline" | tar -xf - -C "$work/project"
cd "$work/project"
# The old study requires its own baseline compiler checkout.
mkdir .deps
for name in upstream patcher ckb zig zig-0.14.1.tar.xz; do
  if [[ -e "$root/.deps/$name" ]]; then ln -s "$root/.deps/$name" ".deps/$name"; fi
done
if git -C "$compiler" cat-file -e "$(cat compiler.rev)^{commit}" 2>/dev/null; then
  git clone -q --shared --no-checkout "$compiler" .deps/cellscript
  git -C .deps/cellscript checkout -q --detach "$(cat compiler.rev)"
fi
lab=research/admission
node "$current/compare.mjs" "$lab" "$current" | tee "$work/comparison.json"
cmp "$current/comparison.json" "$work/comparison.json"
cp "$current"/{compiler.rev,signed.json,evidence.json} "$lab/"
git -C "$root" show "7a1d271f77882626b7a6b845ee737478604e04c2:$lab/replay.sh" >"$lab/replay.sh"
if [[ -n ${CKB_SDK_REPO:-} ]]; then
  "./$lab/replay.sh" "$compiler" "$CKB_SDK_REPO"
else
  "./$lab/replay.sh" "$compiler"
fi
echo "Verified the signed deployment at $(cat "$lab/compiler.rev")"
