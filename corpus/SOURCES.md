# Provenance of the corpus

Eight public Clarity contracts, ported to Lucid v0.7 and then migrated to the v0.8 conventions. Survey of December 5, 2026.
Each folder contains `original.clar` (exact copy of the source), the `.luc` port and its compiled output `.clar` (epoch 4.1).

## Contracts

| Folder | Contract | Use | Source | Commit | Licence |
|---|---|---|---|---|---|
| `stx-defi/` | `stx-defi` (DeFi Lending) | STX vault: deposit, borrowing, interest, yield; `as-contract?` | [stacks-network/docs, `docs/cookbook/clarity/example-contracts/defi-lending.md`](https://github.com/stacks-network/docs/blob/ec7a7720a7603226a97af9fb5180af0c61586055/docs/cookbook/clarity/example-contracts/defi-lending.md) | repository `ec7a7720a7603226a97af9fb5180af0c61586055`; file last modified by `3b878adcfebd20b84c5e7ef2d5a50a0ef4779105` | CC0-1.0 |
| `megapont-nft/` | `megapont-ape-club-nft` | SIP-009 collection, paid mint split across 4 wallets, built-in marketplace, commission trait | [stacks-network/docs, `…/megapont-ape-club-nft.md`](https://github.com/stacks-network/docs/blob/ec7a7720a7603226a97af9fb5180af0c61586055/docs/cookbook/clarity/example-contracts/megapont-ape-club-nft.md) | same | CC0-1.0 (see [reservation](#reservation-on-the-cookbook-pages)) |
| `send-many/` | `send-many` | Batched STX transfers; `map` and `fold` with named callbacks | [stacks-network/docs, `…/send-many.md`](https://github.com/stacks-network/docs/blob/ec7a7720a7603226a97af9fb5180af0c61586055/docs/cookbook/clarity/example-contracts/send-many.md) | same | CC0-1.0 (see [reservation](#reservation-on-the-cookbook-pages)) |
| `bns-zonefile-resolver/` | `zonefile-resolver` | BNS-V2 ecosystem: cross-contract calls, nested tuples, buffers | [Trust-Machines/BNS-V2, `contracts/zonefile-resolver.clar`](https://github.com/Trust-Machines/BNS-V2/blob/73611b62ceac5be785e8066745a6ba64fd143bc0/contracts/zonefile-resolver.clar) | repository `73611b62ceac5be785e8066745a6ba64fd143bc0`; file `687af5e96a43d0414b0c39211c547a74f77d7a74` | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `executor-dao/` | `executor-dao` | DAO core: traits, `map` over a list, historical `as-contract` (Clarity 1) | [Clarity-Innovation-Lab/executor-dao, `contracts/executor-dao.clar`](https://github.com/Clarity-Innovation-Lab/executor-dao/blob/a8f218ec860c930b7b2daec9cc9ff762473f4531/contracts/executor-dao.clar) | repository `a8f218ec860c930b7b2daec9cc9ff762473f4531`; file `aa748ceecbad201c226ecbba4d7111995851e7f5` | MIT ([licence](LICENSES/LICENSE-Clarity-Innovation-Lab-executor-dao)) |
| `zest-dao-multisig/` | `dao-multisig` | Governance multisig: lists, thresholds, delays on `stacks-block-time`, nested events | [Zest-Protocol/zest-v2-contracts, `mainnet/contracts/dao/dao-multisig.clar`](https://github.com/Zest-Protocol/zest-v2-contracts/blob/f2fce52672bf5bca2c082a132b7ea6edd769b324/mainnet/contracts/dao/dao-multisig.clar) | repository `f2fce52672bf5bca2c082a132b7ea6edd769b324`; file `1e97ac2f3fdba14543f93f0f8a121aec66094ea5` | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `zest-dao-executor/` | `dao-executor` | Proposal executor: `impl-trait`, `as-contract?` with `with-all-assets-unsafe` | [same repository, `mainnet/contracts/dao/dao-executor.clar`](https://github.com/Zest-Protocol/zest-v2-contracts/blob/f2fce52672bf5bca2c082a132b7ea6edd769b324/mainnet/contracts/dao/dao-executor.clar) | same | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `zest-dao-treasury/` | `dao-treasury` | Treasury: STX or SIP-010 withdrawal under `as-contract?` with `with-stx` / `with-ft` | [same repository, `mainnet/contracts/dao/dao-treasury.clar`](https://github.com/Zest-Protocol/zest-v2-contracts/blob/f2fce52672bf5bca2c082a132b7ea6edd769b324/mainnet/contracts/dao/dao-treasury.clar) | same | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |

Original versions: `stx-defi` and `send-many` run in Clarity 4; `megapont-ape-club-nft` and `zonefile-resolver` are in Clarity 2; `executor-dao` in Clarity 1 (replayed in Clarity 2, epoch 2.5); the three Zest contracts in Clarity 6, epoch 4.0.

### Reservation on the cookbook pages

The `stacks-network/docs` repository is under CC0-1.0, and the three contracts are published there as they are.
`megapont-ape-club-nft` and `send-many` are, however, contracts deployed by third parties (the page credits @MegapontNFT for the first one): the licence is that of the repository that republishes them, not a licence explicitly granted by their authors. This is the weakest point of the set; removing them leaves six contracts (five projects) without reservation.

## Licences

The MIT-licensed contracts and dependencies are redistributed with the licence of their upstream repository, copied byte for byte from the commit pinned above (each file has the git blob hash of the upstream `LICENSE` at that commit):

| File | Upstream `LICENSE` | Copyright line |
|---|---|---|
| [LICENSES/LICENSE-Trust-Machines-BNS-V2](LICENSES/LICENSE-Trust-Machines-BNS-V2) | Trust-Machines/BNS-V2 at `73611b62ceac5be785e8066745a6ba64fd143bc0` | Copyright (c) 2024 Trust Machines |
| [LICENSES/LICENSE-Clarity-Innovation-Lab-executor-dao](LICENSES/LICENSE-Clarity-Innovation-Lab-executor-dao) | Clarity-Innovation-Lab/executor-dao at `a8f218ec860c930b7b2daec9cc9ff762473f4531` | Copyright (c) 2022 Marvin Janssen |
| [LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts) | Zest-Protocol/zest-v2-contracts at `f2fce52672bf5bca2c082a132b7ea6edd769b324` | Copyright (c) Zest Protocol. |

The CC0-1.0 contracts of `stacks-network/docs` need no licence file. The SIP-009 and SIP-010 traits are copies of contracts published on Stacks mainnet (see [examples/standards/SOURCES.md](../examples/standards/SOURCES.md)). The ports (`.luc`), their compiled outputs and the files written for the corpus (`sim-helpers/`, the `BNS-V2.clar` stub, the adjacent `.json` files) are part of Lucid; derived files keep the upstream licence of what they derive from, as stated in the tables.

## Dependencies (`deps/`)

| File | Role | Source | Licence |
|---|---|---|---|
| `dao-traits.clar` | Traits `upgradable` and `proposal-script` | Zest-Protocol/zest-v2-contracts, `mainnet/contracts/dao/dao-traits.clar`, same commit | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `ft-trait.clar`, `wstx.clar` | Local SIP-010 trait and wrapped STX token | Zest-Protocol/zest-v2-contracts, `local-testing/contracts/utility/token/`, same commit | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `proposal-trait.clar`, `extension-trait.clar` | ExecutorDAO traits | Clarity-Innovation-Lab/executor-dao, `contracts/traits/`, same commit | MIT ([licence](LICENSES/LICENSE-Clarity-Innovation-Lab-executor-dao)) |
| `commission-trait.clar` | Trait `commission` expected by Megapont (`.commission-trait.commission`) | Trust-Machines/BNS-V2, `contracts/commission-trait.clar`, file `df98316837057047bc3d4d2de96a76fcfefec04e`. The cookbook page does not reproduce this trait; the one of BNS-V2 has the signature the contract uses. | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `nft-trait.clar`, `sip-010-trait-ft-standard.clar` (+ `.json`) | SIP-009 and SIP-010 traits | Copies of `examples/standards/` of this repository (see its [SOURCES.md](../examples/standards/SOURCES.md)) | — |
| `bns-v2-real/BNS-V2.clar`, `bns-v2-real/commission-trait.clar` (+ `.json` written for the corpus) | The real BNS-V2 (1,879 lines, Clarity 2), to type-check the port against it | Trust-Machines/BNS-V2, `contracts/BNS-V2.clar`, file `397974bd1cea6d681519b7c756f539cfff32b4b9` | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `BNS-V2.clar` | **Stub written for the corpus.** The two maps and the signatures of the three functions read by `zonefile-resolver` are copied from the real BNS-V2; `can-resolve-name` is simplified and two `stub-*` functions serve the tests. | derived from Trust-Machines/BNS-V2 | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |

`sim-helpers/` contains nine small test contracts written for the corpus (commissions, proposals, extension).

## Excluded

| Candidate | Reason |
|---|---|
| sBTC (`stacks-sbtc/sbtc`) and boot contracts of `stacks-network/stacks-core` | GPL-3.0, not a permissive licence |
| `nft-marketplace` (hirosystems/platform-template-nft-marketplace-dapp, MIT; also in the cookbook) | Copy of `tiny-market` from clarity-lang/book, under CC-BY-SA-4.0: non-permissive origin. Ported, then removed. |
| Full BNS-V2 | 1,879 lines, beyond the size range; `zonefile-resolver` replaces it |

Consequence: the corpus contains neither an AMM nor an sBTC contract. A permissively licensed pool of modest size remains to be found.

## Reproducing

One command replays everything, in about 11 seconds:

```bash
cargo build --release --locked           # once
npm ci --prefix tests                    # once
npm run test:corpus --prefix tests       # or: corpus/check.sh
```

It is part of `npm test --prefix tests`. It chains four steps, which can also be run one by one from `corpus/`:

```bash
./compile-all.sh                               # recompiles the eight ports for Clarity 7 (epoch 4.1)
node equivalence.mjs [suite]                   # six simnet scenarios, original (original epoch) against port (4.1), and ABI
repro/replay.sh --check                        # reproductions, compared with repro/outputs-v0.8.txt
python3 -I metrics.py --detail --before metrics-v0.7.txt
```

The compiler is `target/release/lucidc`; `LUCIDC=/path` selects another one. `node_modules` is a link to `../tests/node_modules` (Clarinet SDK 4.2.0), which `check.sh` creates if it is missing. `metrics-v0.7.txt` keeps the corpus measurements before migration. The simnet projects and the full log (`sim/equivalence.log`) are written to `sim/`, outside the repository.
