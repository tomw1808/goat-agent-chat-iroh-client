#!/bin/sh
# Builds the browser client into web/pkg. It needs, and never installs:
# - Rust with the target wasm32-unknown-unknown,
# - a clang that can compile for wasm32 (ring has C code; Apple's clang cannot), named in
#   CC_wasm32_unknown_unknown if it is not the default one,
# - the wasm-bindgen program in exactly the version Cargo.toml names.
set -eu
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
# Small rather than fast; wasm-bindgen reads a section that stripping would remove.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_STRIP=none
cargo rustc --locked --release --lib --crate-type cdylib --target wasm32-unknown-unknown \
  --target-dir "$target" --manifest-path "$root/Cargo.toml"
"${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$root/web/pkg" \
  "$target/wasm32-unknown-unknown/release/goat_join.wasm"
ls -l "$root/web/pkg"
