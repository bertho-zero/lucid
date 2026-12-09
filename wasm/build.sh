#!/bin/bash
# Builds the playground: the compiler for WebAssembly, `lucidc import` included, without the
# command line, Clarinet, the language server and the network (src/playground.rs), into
# target/wasm32-unknown-unknown/wasm/lucidc.wasm, with the target that rust-toolchain.toml lists.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo rustc --locked --lib --profile wasm --target wasm32-unknown-unknown \
  --no-default-features --crate-type cdylib
echo target/wasm32-unknown-unknown/wasm/lucidc.wasm
