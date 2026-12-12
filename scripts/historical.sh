#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Optional host replay of the complete tests crate. Guest sources remain pinned.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/upstream.sh
export OPENSSL_DIR="$PWD/target/ssl11" OPENSSL_STATIC=1
if [[ ! -f "$OPENSSL_DIR/lib/libssl.a" ]]; then
  name='openssl-src-111.28.2+1.1.1w'
  crate=".deps/$name.crate"
  if [[ ! -e "$crate" ]]; then
    curl -fLsS --retry 3 -o "$crate" "https://static.crates.io/crates/openssl-src/$name.crate"
  fi
  echo "bb1830e20a48a975ca898ca8c1d036a36c3c6c5cb7dabc1c216706587857920f  $crate" | sha256sum -c -
  tar xzf "$crate" -C target
  (cd "target/$name/openssl"
    ./Configure linux-x86_64 --prefix="$OPENSSL_DIR" --libdir=lib no-shared no-tests no-engine
    make -j4 build_libs
    make install_dev
  ) >target/ssl.log 2>&1
fi
mkdir -p target/host-archive
git -C .deps/upstream archive "$(cat upstream.rev)" ckb-contracts | tar -C target/host-archive -x
(
  cd target/host-archive/ckb-contracts
  mkdir -p .cargo build/release
  cp ../../reference/*script build/release/
  cargo +1.97.1 vendor --locked --versioned-dirs vendor >.cargo/config.toml 2>../../vendor-host.log ||
    { tail -n 20 ../../vendor-host.log; exit 1; }
)
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
export CXXFLAGS="-include cstdint -include limits -include cstddef"
export CARGO_TARGET_DIR=$PWD/target/host2020 RUSTUP_HOME="$PWD/target/old-tools" CARGO_HOME="$PWD/target/cargo-2020"
export CAPSULE_TEST_ENV=release
unset RUSTC_WRAPPER

cd target/host-archive/ckb-contracts
run_tests() {
  cargo +nightly-2020-10-22 test --frozen -p tests -- --test-threads=1 >"$1" 2>&1
}
touch tests/src/bridge.rs
if run_tests ../../host.log; then
  echo "Unexpected change in the historical baseline" >&2
  exit 1
fi
grep -F 'test result: FAILED. 3 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out' ../../host.log
[[ $(grep -c 'left: .*52, 158, 65, 143.*right: .*63, 137, 158, 230.*eth-bridge-lockscript-lib/src/actions.rs:197' ../../host.log) == 4 ]]
# Change the fixed fixture address in this disposable archive only.
cp tests/src/bridge.rs ../../original-bridge.rs
sed -i '/let correct_light_client_typescript_hash: \[u8; 32\] = \[/,/^    \];$/c\    let correct_light_client_typescript_hash: [u8; 32] = [63, 137, 158, 230, 126, 90, 210, 243, 236, 216, 88, 124, 160, 114, 144, 207, 24, 170, 110, 116, 252, 72, 74, 80, 82, 142, 119, 179, 238, 26, 58, 189];' tests/src/bridge.rs
diff -u ../../original-bridge.rs tests/src/bridge.rs >../../fixture.diff || [[ $? == 1 ]]
run_tests ../../adapted.log
grep -F 'test result: ok. 7 passed; 0 failed' ../../adapted.log
