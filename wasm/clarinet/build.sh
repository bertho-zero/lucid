#!/bin/bash
# Builds Clarinet's check for the playground (wasm/clarinet/src/lib.rs) into target/clarinet/pkg/:
# clarinet_bg.wasm, the module, and clarinet.js, the bindings that wasm-bindgen writes for a page
# (`--target web`); with licences.json and licences/, the crates that the module holds, their
# licences and their texts (licences.mjs). The Rust of rust-toolchain.toml and its target
# wasm32-unknown-unknown, as wasm/build.sh; the crates of wasm/clarinet/Cargo.lock.
#
# Two tools, at these versions exactly, and Node to run the second:
#   - wasm-bindgen 0.2.130, the version of the crate wasm-bindgen in Cargo.lock;
#   - wasm-opt of Binaryen version_123, its build for Node (`-Oz`: 4.7 MB → 3.3 MB).
# WASM_BINDGEN and WASM_OPT name them; otherwise they are taken from bin/ (which git ignores),
# downloaded there once from their releases and checked against the SHA-256 below. The release of
# wasm-bindgen is for Linux x86-64; elsewhere, install that version into bin/ with
#   cargo install --locked wasm-bindgen-cli --version 0.2.130 --root bin/wasm-bindgen-0.2.130
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD

BINDGEN_VERSION=0.2.130
BINDGEN_ARCHIVE=wasm-bindgen-$BINDGEN_VERSION-x86_64-unknown-linux-musl.tar.gz
BINDGEN_SHA256=9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f
BINARYEN_VERSION=version_123
BINARYEN_ARCHIVE=binaryen-$BINARYEN_VERSION-node.tar.gz
BINARYEN_SHA256=06348c074a5847ce205012ddd6a35578b9622eea0709fd8ab9ec7ba552f21066

# A release archive downloaded into bin/, checked, then the files named extracted into `into`.
fetch() {
  local url=$1 sum=$2 into=$3
  shift 3
  local archive
  archive=$(mktemp "$root/bin/download.XXXXXX")
  echo "downloading $url" >&2
  curl -fsSL --retry 3 -o "$archive" "$url"
  local found
  found=$( (command -v sha256sum >/dev/null && sha256sum "$archive" || shasum -a 256 "$archive") | cut -d' ' -f1)
  if [[ $found != "$sum" ]]; then
    rm -f "$archive"
    echo "$url: its SHA-256 is not $sum" >&2
    exit 1
  fi
  mkdir -p "$into"
  tar -xzf "$archive" -C "$into" --strip-components=1 "$@"
  rm -f "$archive"
}
mkdir -p bin
bindgen=${WASM_BINDGEN:-$root/bin/wasm-bindgen-$BINDGEN_VERSION/bin/wasm-bindgen}
if [[ -z ${WASM_BINDGEN:-} && ! -x $bindgen ]]; then
  if [[ $(uname -sm) != "Linux x86_64" ]]; then
    echo "wasm-bindgen $BINDGEN_VERSION is missing: cargo install --locked wasm-bindgen-cli --version $BINDGEN_VERSION --root bin/wasm-bindgen-$BINDGEN_VERSION" >&2
    exit 1
  fi
  fetch "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN_VERSION/$BINDGEN_ARCHIVE" \
    "$BINDGEN_SHA256" "bin/wasm-bindgen-$BINDGEN_VERSION/bin" "${BINDGEN_ARCHIVE%.tar.gz}/wasm-bindgen"
fi
if [[ $("$bindgen" --version) != "wasm-bindgen $BINDGEN_VERSION" ]]; then
  echo "$bindgen is not wasm-bindgen $BINDGEN_VERSION" >&2
  exit 1
fi
wasm_opt=${WASM_OPT:-$root/bin/binaryen-$BINARYEN_VERSION/wasm-opt.js}
if [[ -z ${WASM_OPT:-} && ! -f $wasm_opt ]]; then
  fetch "https://github.com/WebAssembly/binaryen/releases/download/$BINARYEN_VERSION/$BINARYEN_ARCHIVE" \
    "$BINARYEN_SHA256" "bin/binaryen-$BINARYEN_VERSION"
fi
# The build for Node is a script; a binary of Binaryen, given by WASM_OPT, runs as it is.
optimize() {
  if [[ $wasm_opt == *.js ]]; then node "$wasm_opt" "$@"; else "$wasm_opt" "$@"; fi
}

# CARGO, if set, is the cargo to run. The paths of the machine are left out of the module: the
# sources are named from Cargo's home and from the repository, so that the module is the same
# wherever it is built.
cargo=${CARGO:-cargo}
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$root=/lucid"
"$cargo" build --locked --release --target wasm32-unknown-unknown \
  --manifest-path wasm/clarinet/Cargo.toml --target-dir target/clarinet
pkg=target/clarinet/pkg
rm -rf "$pkg"
"$bindgen" --target web --no-typescript --out-dir "$pkg" --out-name clarinet \
  target/clarinet/wasm32-unknown-unknown/release/lucid_clarinet.wasm
# The features that Rust enables for wasm32-unknown-unknown, which the module uses.
optimize "$pkg/clarinet_bg.wasm" -Oz -o "$pkg/clarinet_bg.opt.wasm" \
  --enable-bulk-memory --enable-mutable-globals --enable-nontrapping-float-to-int \
  --enable-sign-ext --enable-reference-types --enable-multivalue
mv "$pkg/clarinet_bg.opt.wasm" "$pkg/clarinet_bg.wasm"
"$cargo" metadata --locked --offline --format-version 1 --filter-platform wasm32-unknown-unknown \
  --manifest-path wasm/clarinet/Cargo.toml | node wasm/clarinet/licences.mjs "$pkg"
echo "$pkg/clarinet_bg.wasm"
