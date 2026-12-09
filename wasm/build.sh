#!/bin/bash
# Builds the playground: the compiler for WebAssembly, without the command line, Clarinet, the
# language server and the network (src/playground.rs), with the target that rust-toolchain.toml
# lists, into two modules: target/wasm32-unknown-unknown/wasm/lucidc.wasm, which the page loads
# with itself, and lucidc-import.wasm beside it, the same compiler with `lucid_import` (the feature
# `import`), which the page loads when it converts a Clarity contract (v0.17, step 17g).
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/wasm32-unknown-unknown/wasm
build() {
  cargo rustc --locked --lib --profile wasm --target wasm32-unknown-unknown \
    --no-default-features --crate-type cdylib "$@"
}
build --features import
cp "$out/lucidc.wasm" "$out/lucidc-import.wasm"
build
echo "$out/lucidc.wasm"
echo "$out/lucidc-import.wasm"
