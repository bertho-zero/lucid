#!/bin/bash
# Replays each reproduction with target/release/lucidc and writes outputs-v0.8.txt
# (diagnostic if the compilation fails, Clarity produced otherwise).
# Usage: ./replay.sh           rewrites outputs-v0.8.txt
#        ./replay.sh --check   compares with outputs-v0.8.txt without modifying it
set -uo pipefail
cd "$(dirname "$0")"
L=$(realpath "${LUCIDC:-../../target/release/lucidc}")
out=$(mktemp)
for f in [0-9]*.luc; do
  echo "## $f"
  if r=$("$L" "$f" 2>&1); then echo "compiles:"; echo "$r" | sed '/^$/d; s/^/    /'; else echo "$r"; fi
done > "$out"
{
  echo "## 13 local Clarity 2 dependency (real BNS-V2, adjacent .json present)"
  (cd ../bns-zonefile-resolver && "$L" ZonefileResolver.luc --contract-name zonefile-resolver \
    --dep BNS-V2=../deps/bns-v2-real/BNS-V2.clar --dep commission-trait=../deps/bns-v2-real/commission-trait.clar \
    --dep "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait=$PWD/../deps/nft-trait.clar" 2>&1 > /dev/null) && echo "compiles"
} >> "$out"
if [ "${1:-}" = --check ]; then
  diff -u outputs-v0.8.txt "$out" && echo "ok  reproductions: outputs identical to repro/outputs-v0.8.txt"; s=$?; rm "$out"; exit $s
fi
mv "$out" outputs-v0.8.txt; chmod 644 outputs-v0.8.txt; cat outputs-v0.8.txt
