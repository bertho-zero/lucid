#!/bin/bash
# Recompiles each port for Clarity 7 (epoch 4.1, the only target of Lucid) with
# target/release/lucidc; the output stays in <name>.clar, next to the .luc. A warning is a
# failure (--deny-warnings): each port fixes its own or justifies them with @allow.
# The six contracts of the Esbee DAO system call each other: they are built as one project
# (esbee-bond-staker/lucid.json, whose out_dir writes each <name>.clar next to the sources).
# Usage: ./compile-all.sh   (LUCIDC=/path/lucidc for another compiler)
set -euo pipefail
cd "$(dirname "$0")"
L=$(realpath "${LUCIDC:-../target/release/lucidc}")
[ -x "$L" ] || { echo "compiler not found: $L (cargo build --release --locked)" >&2; exit 1; }
one() { # folder source contract-name deps...
  local dir=$1 src=$2 name=$3; shift 3
  local deps=(); for d in "$@"; do deps+=(--dep "$d"); done
  (cd "$dir" && "$L" "$src" --contract-name "$name" --epoch 4.1 --deny-warnings "${deps[@]}" -o "$name.clar")
  echo "ok  $dir/$name.clar"
}
one stx-defi StxDefi.luc stx-defi
one send-many SendMany.luc send-many
one megapont-nft MegapontApeClub.luc megapont-ape-club-nft nft-trait=../deps/nft-trait.clar commission-trait=../deps/commission-trait.clar
one bns-zonefile-resolver ZonefileResolver.luc zonefile-resolver BNS-V2=../deps/BNS-V2.clar
one executor-dao ExecutorDao.luc executor-dao proposal-trait=../deps/proposal-trait.clar extension-trait=../deps/extension-trait.clar
one zest-dao-executor DaoExecutor.luc dao-executor dao-traits=../deps/dao-traits.clar
one zest-dao-multisig DaoMultisig.luc dao-multisig dao-traits=../deps/dao-traits.clar dao-executor=../zest-dao-executor/original.clar
one zest-dao-treasury DaoTreasury.luc dao-treasury ft-trait=../deps/ft-trait.clar wstx=../deps/wstx.clar
"$L" build --manifest esbee-bond-staker/lucid.json --epoch 4.1 --deny-warnings > /dev/null
echo "ok  esbee-bond-staker/: iou-bond-btc-1, iou-bond-stx-1, bond-treasury-1, esbee-dao-bond-staker-1, bond-bridge-1, esbee-dao-1"

# Additional check: the port of zonefile-resolver is type-checked against the real BNS-V2
# (Clarity 2), declared here as a qualified dependency. The same check as a local dependency
# `.BNS-V2`, with its adjacent .json, is case 13 of repro/replay.sh (BACKLOG, I1).
A=SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF
tmp=$(mktemp -d)
grep -q '\.BNS-V2\.' bns-zonefile-resolver/ZonefileResolver.luc
sed "s/\.BNS-V2\./'$A.BNS-V2./g" bns-zonefile-resolver/ZonefileResolver.luc > "$tmp/ZonefileResolver.luc"
"$L" "$tmp/ZonefileResolver.luc" --contract-name zonefile-resolver \
  --dep "$A.BNS-V2=$PWD/deps/bns-v2-real/BNS-V2.clar" --dep "$A.commission-trait=$PWD/deps/bns-v2-real/commission-trait.clar" \
  --dep "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait=$PWD/deps/nft-trait.clar" -o "$tmp/out.clar"
echo "ok  zonefile-resolver against the real BNS-V2"
rm -r "$tmp"
