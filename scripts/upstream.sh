#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Rebuild historical Rust contracts inside an ignored archive. No guest Rust
# source, lockfile or compiler source changes in either checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/prepare.sh
scripts/zig.sh
mkdir -p target/{reference,upstream}
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
rev=$(cat upstream.rev)
git -C .deps/upstream archive "$rev" ckb-contracts | tar -C target/upstream -x
if [[ ! -x target/old-tools/toolchains/nightly-2020-10-22-x86_64-unknown-linux-gnu/bin/rustc ]]; then
  RUSTUP_HOME="$PWD/target/old-tools" rustup toolchain install nightly-2020-10-22 \
    --profile minimal --target riscv64imac-unknown-none-elf --no-self-update
fi
(
  cd target/upstream/ckb-contracts
  # Stop pre-2024 Cargo from trying to parse the surrounding MIT project's
  # manifest. Each original guest is already excluded from the host workspace.
  for manifest in contracts/*/Cargo.toml; do
    printf '\n[workspace]\n' >>"$manifest"
  done
  mkdir -p .cargo
  set -- contracts/*/Cargo.toml
  first=$1
  shift
  args=()
  for item in "$@"; do args+=(--sync "$item"); done
  cargo +1.97.1 vendor --locked --manifest-path "$first" "${args[@]}" --versioned-dirs vendor \
    >.cargo/config.toml 2>../../vendor.log || { tail -n 20 ../../vendor.log; exit 1; }
)
(
  # Mirror Capsule v0.2.3 release linker settings. Keep paths deterministic.
  export CC_riscv64imac_unknown_none_elf=$PWD/scripts/clang AR_riscv64imac_unknown_none_elf=$PWD/scripts/llvm-ar
  export CARGO_TARGET_DIR=$PWD/target/guests-2020 RUSTUP_HOME="$PWD/target/old-tools" CARGO_HOME="$PWD/target/cargo-2020"
  export RUSTFLAGS="-Z pre-link-arg=-zseparate-code -Z pre-link-arg=-zseparate-loadable-segments -C link-arg=-s --remap-path-prefix=$PWD=/workspace"
  export RUSTC_WRAPPER="$PWD/scripts/guest-rustc"
  cd target/upstream/ckb-contracts
  mkdir -p build/release
  for d in contracts/*; do
   cargo +nightly-2020-10-22 build --frozen --manifest-path "$d/Cargo.toml" --target riscv64imac-unknown-none-elf --release
  done
  cp "$CARGO_TARGET_DIR"/riscv64imac-unknown-none-elf/release/*script build/release/
  wc -c build/release/*script
)
# CKB-VM version 0 uses the upstream Capsule binary postprocessor.
cargo +1.97.1 build --locked --manifest-path .deps/patcher/Cargo.toml --target-dir target/patcher-target
for binary in target/upstream/ckb-contracts/build/release/*script; do
  target/patcher-target/debug/ckb-binary-patcher -i "$binary" -o "target/reference/${binary##*/}"
done
cp .deps/upstream/ckb-contracts/tests/deps/simple_udt target/reference/
(cd target/reference; sha256sum -c ../../scripts/guest.sha256)
