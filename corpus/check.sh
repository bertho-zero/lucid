#!/bin/bash
# Replays the whole corpus with target/release/lucidc (or LUCIDC=/path/lucidc):
#   1. compiles the fourteen ports for Clarity 7, epoch 4.1 (compile-all.sh): the eight contracts
#      of the first survey, and the six of the Esbee DAO system (esbee-bond-staker/);
#   2. replays the ten simnet scenarios, the original in its original epoch against the port in
#      4.1, and compares the ABI (equivalence.mjs; full log in sim/equivalence.log), with the
#      cumulated runtime of each scenario;
#   3. replays the reproductions of repro/ and compares with repro/outputs-v0.8.txt;
#   4. prints the metrics, with the bytes of each original and of its port, then before (v0.7,
#      v0.8 before the standard library, before the asset
#      outflows, before the lists of v0.10, before the naming rule of v0.11, before the storage
#      of v0.11, before its control flow, then before snake_case) → after.
# Usage: corpus/check.sh        or: npm run test:corpus --prefix tests
# Requirements: cargo build --release --locked; npm ci --prefix tests; Clarinet 4.3.0.
set -euo pipefail
cd "$(dirname "$0")"
[ -e node_modules ] || ln -s ../tests/node_modules node_modules
[ -d node_modules/@stacks/clarinet-sdk ] || { echo "Clarinet SDK missing: npm ci --prefix tests" >&2; exit 1; }
./compile-all.sh
mkdir -p sim
if node equivalence.mjs > sim/equivalence.log 2>&1; then
  grep -E '^(IDENTICAL|DIVERGENT)|cumulated runtime' sim/equivalence.log
else
  grep -E -A3 '^(IDENTICAL|DIVERGENT|ABI differs|  step|  private function)' sim/equivalence.log || tail -30 sim/equivalence.log
  echo "equivalence: FAILED (log: corpus/sim/equivalence.log)" >&2; exit 1
fi
[ "$(grep -c '^IDENTICAL' sim/equivalence.log)" = 10 ] || { echo "equivalence: 10 comparisons expected" >&2; exit 1; }
repro/replay.sh --check
python3 -I metrics.py --sizes --before metrics-v0.7.txt
echo; echo "Since the v0.8 state before the standard library (metrics-before-stdlib.txt):"
python3 -I metrics.py --before metrics-before-stdlib.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the asset outflows (metrics-before-assets.txt):"
python3 -I metrics.py --before metrics-before-assets.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the lists of v0.10 (metrics-before-lists.txt):"
python3 -I metrics.py --before metrics-before-lists.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the naming rule of v0.11 (metrics-before-naming.txt):"
python3 -I metrics.py --before metrics-before-naming.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the storage of v0.11 (metrics-before-storage.txt):"
python3 -I metrics.py --before metrics-before-storage.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the control flow of v0.11 (metrics-before-flow.txt):"
python3 -I metrics.py --before metrics-before-flow.txt | sed -n '/^| contract | backticks/,$p'
echo; echo "Since the state before the snake_case of v0.11 (metrics-before-snake.txt):"
python3 -I metrics.py --before metrics-before-snake.txt | sed -n '/^| contract | backticks/,$p'
echo "corpus: OK"
