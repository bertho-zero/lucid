#!/bin/bash
# Builds the playground: the compiler for WebAssembly, without the command line, Clarinet, the
# language server and the network (src/playground.rs), into
# target/wasm32-unknown-unknown/wasm/lucidc.wasm. It needs the target of the toolchain of
# rust-toolchain.toml: rustup target add wasm32-unknown-unknown.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo rustc --locked --lib --profile wasm --target wasm32-unknown-unknown \
  --no-default-features --crate-type cdylib
echo target/wasm32-unknown-unknown/wasm/lucidc.wasm
