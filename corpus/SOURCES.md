# Provenance of the corpus

Eight public Clarity contracts, ported to Lucid v0.7 and then migrated to the v0.8 conventions (survey of December 5, 2026), and the six contracts of the Esbee DAO system, deployed on mainnet and ported to Lucid 0.13 (December 7, 2026, [below](#the-esbee-dao-system)).
Each folder of the first eight contains `original.clar` (exact copy of the source), the `.luc` port and its compiled output `.clar` (epoch 4.1); the folder of the Esbee DAO system holds its six contracts.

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

## The Esbee DAO system

Six contracts deployed together on Stacks mainnet by `SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00`, which call each other: a pooled staker of pox-5 Bitcoin Staking Bonds (sBTC and STX), its treasury, two non-transferable receipt tokens, an L1 bridge over the sBTC protocol, and a DAO that holds the operator's powers. Folder `esbee-bond-staker/`: `original/<name>.clar`, the six deployed sources, byte for byte as the Hiro API returns them in the deploy transactions (`smart_contract.source_code`); the six ports `.luc`; their compiled outputs `<name>.clar`, written by `lucidc build` (`lucid.json`, `out_dir: "."`); the simnet scenarios (`scenarios.mjs`).

| Contract | Port | Role | Deploy transaction | Stacks block | Burn block | Time (UTC) |
|---|---|---|---|---:|---:|---|
| `bond-treasury-1` | `BondTreasury.luc` | Holds the pooled sBTC principal; pays out for the staker, opens sBTC withdrawals for the bridge | `0x1dc7293474be86914f8ca095f3bba1278b8337aeff076dd12301a15b35af3865` | 8,911,611 | 965,372 | 2026-09-03 21:08:24 |
| `iou-bond-btc-1` | `IouBondBtc.luc` | Receipt of a member's sBTC principal, and of the part locked in a withdrawal (two tokens) | `0x69fe815246753c5f2b85a1c493328e4e4d3be52d0cdb403c9d959eae12d6870c` | 8,911,611 | 965,372 | 2026-09-03 21:08:24 |
| `iou-bond-stx-1` | `IouBondStx.luc` | Receipt of a member's STX leg | `0x19f17c031d16ce307315b930f4021bd113cab94a7970b9f091d6905ee693c2a8` | 8,911,611 | 965,372 | 2026-09-03 21:08:24 |
| `esbee-dao-bond-staker-1` | `BondStaker.luc` | The pox-5 staker: deposits, epochs and rolls from bond to bond, rewards, exits, early unstake, wind-down | `0x73f4e6faf948290f67f32dea26f7210dfc884713d5c43f636b54cee23cc8ac52` | 8,911,627 | 965,372 | 2026-09-03 21:11:26 |
| `bond-bridge-1` | `BondBridge.luc` | Joining with bitcoin (address commit and reveal, or claim by signature; the inputs of the deposit read from raw transactions) and leaving to bitcoin | `0x30267b536e7085d1ee136967a51ac7002aba200046e87ccf64927b2a0e150b1f` | 8,911,634 | 965,373 | 2026-09-03 21:13:10 |
| `esbee-dao-1` | `EsbeeDao.luc` | Proposals, votes weighted by `sqrti` of the committed sats, execution of the operator's powers | `0x0596702e095828198c2133648ce79eea37c2b31616447a267453b04faf2946aa` | 8,911,644 | 965,373 | 2026-09-03 21:14:42 |

All six are Clarity 6 (`clarity_version` 6 in the deploy transactions; 112,314 bytes in all). On mainnet the deployer then called `initialize`, `update-operator`, `trust-signer-manager` (twice) and `bind-next-bond` on the staker. The transactions were read on the Hiro API (`/extended/v1/address/…/transactions`) on December 7, 2026.

**Upstream.** [fastpool/sbtc-pool-bond-staker](https://github.com/fastpool/sbtc-pool-bond-staker), licence CC0-1.0 (its `LICENSE`, blob `0e259d42c996742e9e3cba14c677129b2c1b6311`). The repository keeps the contracts under their simnet names (`contracts/bond-staker.clar`…) with a fuzzing surface marked `;; #[env(simnet)]`; its script `scripts/build-network.mjs mainnet` strips that surface, writes the pox-5 boot address of mainnet and gives each contract its published name. Run on commit `6e7261d9bef1285eb9b61e5f95f27f0be7b0ba10` (September 3, 2026, 23:05 +0200, minutes before the deployment), it gives the six deployed sources byte for byte (and so does `b1b94f6b326f7ae6df247859d2f0acc02f38932b`, which changes only testnet files). The next commit, `259a84ec409b5665a78278cf36cfe1f2fd9e455c`, fixes [issue #8](https://github.com/fastpool/sbtc-pool-bond-staker/issues/8) in the staker: `get-unattributed-principal` counts the sats announced over the bridge (`announced-sats`) as attributed. **The deployed staker does not have that fix, and the port reproduces the deployed behaviour, the bug included.** The scenarios are translated from the upstream tests (`tests/*.test.ts`, vitest and the Clarinet SDK) at the same commit.

**Licence.** CC0-1.0, like the cookbook contracts: no licence file is needed (see [Licences](#licences)).

**What the simnet provides.** The simnet of Clarinet 4.2.0 (the SDK of `tests/node_modules`) runs pox-5 as a boot contract and embeds `sbtc-registry`, `sbtc-token` and `sbtc-deposit`, deployed when a Clarinet `requirements` entry names an sBTC contract (as upstream does). Its deployment plan rewrites the mainnet boot address `SP000000000000000000002Q6VF78` of the originals to the simnet one (`remap-principals`): the six originals deploy unchanged, as Clarity 6 at epoch 4.0 as well as Clarity 7 at epoch 4.1. `sbtc-withdrawal`, which Clarinet would fetch from the network, is replaced by a stub written for the corpus (`deps/sbtc-withdrawal.clar`, below), seeded in `.cache/requirements`: the scenarios run offline. pox-5 stakes only through a registered signer manager: three small managers written for the corpus stand for the fastpool managers of mainnet (`sim-helpers/bond-manager-*.clar`). In the simnet of 4.2.0, pox-5's bond admin is `ST72DMR3MJKS7RVBY33JVV7EEJSQ1PYDVHE5T2XC` (the data variable `bond-admin`), not the boot address that the upstream tests, written for the SDK 3.9, used.

What is not simulated: the bitcoin side (a deposit is swept by `sbtc-deposit`'s `complete-deposit-wrapper`, called as the sBTC signer principal, with raw transactions built by the scenario; a withdrawal is ruled on by the stub), the payout of rewards by pox-5 through a signer manager (rewards are bare sBTC transfers to the pool, as in the upstream tests), and the real `sbtc-withdrawal` and fastpool managers. Eight of the 70 error constants of the six contracts are not reached, each guarded by an earlier check: in the bridge, `ERR_INVALID_AMOUNT` (u4001: the pool refuses zero sats first, and `sbtc-deposit` mints nothing below 546 sats) and `ERR_DEPOSIT_CREDITED` (u4007: crediting an outpoint deletes its announcement, and a new one always postdates the sweep, so `ERR_ANNOUNCED_TOO_LATE` comes first); in the DAO, `ERR_NO_LIVE_EPOCH` (u5002: a proposer has weight only once an epoch exists); in the staker, `ERR_NOT_ALLOWLISTED` (u2004: `find-next-bond` takes only an allowlisted bond), `ERR_POSITION_ACTIVE` (u2013: a roll clears the exit it realises), `ERR_UNKNOWN_EPOCH` (u2024), `ERR_QUEUE_PENDING` (u2025: settling commits a queued deposit first; both within the ten epochs of `CATCHUP_STEPS`) and `ERR_NOT_A_CONTRACT` (u2028: pox-5 registers only contracts as signers).

**The interface of the staker.** `original/esbee-dao-bond-staker-1.interface.json` is the interface that the simnet gives of the deployed staker, in Clarity 6 at epoch 4.0. The site gives it to `lucidc import`, for the return types of the functions, in the figure of its page Why Lucid (`site/lib/imported.mjs`). From `corpus/`, `INTERFACES=DIR node equivalence.mjs esbee-lifecycle` writes it again, byte for byte, as `DIR/esbee-dao-bond-staker-1.json`.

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

The CC0-1.0 contracts of `stacks-network/docs` and of `fastpool/sbtc-pool-bond-staker` need no licence file. The SIP-009 trait of `deps/` is a copy of the contract published on Stacks mainnet, which the compiler also ships (see [src/traits/SOURCES.md](../src/traits/SOURCES.md)). The ports (`.luc`), their compiled outputs and the files written for the corpus (`sim-helpers/`, the `BNS-V2.clar` stub, the adjacent `.json` files) are part of Lucid; derived files keep the upstream licence of what they derive from, as stated in the tables.

## Dependencies (`deps/`)

| File | Role | Source | Licence |
|---|---|---|---|
| `dao-traits.clar` | Traits `upgradable` and `proposal-script` | Zest-Protocol/zest-v2-contracts, `mainnet/contracts/dao/dao-traits.clar`, same commit | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `ft-trait.clar`, `wstx.clar` | Local SIP-010 trait and wrapped STX token | Zest-Protocol/zest-v2-contracts, `local-testing/contracts/utility/token/`, same commit | MIT ([licence](LICENSES/LICENSE-Zest-Protocol-zest-v2-contracts)) |
| `proposal-trait.clar`, `extension-trait.clar` | ExecutorDAO traits | Clarity-Innovation-Lab/executor-dao, `contracts/traits/`, same commit | MIT ([licence](LICENSES/LICENSE-Clarity-Innovation-Lab-executor-dao)) |
| `commission-trait.clar` | Trait `commission` expected by Megapont (`.commission-trait.commission`) | Trust-Machines/BNS-V2, `contracts/commission-trait.clar`, file `df98316837057047bc3d4d2de96a76fcfefec04e`. The cookbook page does not reproduce this trait; the one of BNS-V2 has the signature the contract uses. | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `nft-trait.clar` (+ `.json`) | SIP-009 trait, deployed under the local name `nft-trait` for Megapont, its port and its original | A copy of the contract published on Stacks mainnet, as the compiler ships it ([src/traits/SOURCES.md](../src/traits/SOURCES.md)); the copy of the SIP-010 trait that sat beside it, used by nothing, is removed in v0.15 | CC0-1.0 |
| `bns-v2-real/BNS-V2.clar`, `bns-v2-real/commission-trait.clar` (+ `.json` written for the corpus) | The real BNS-V2 (1,879 lines, Clarity 2), to type-check the port against it | Trust-Machines/BNS-V2, `contracts/BNS-V2.clar`, file `397974bd1cea6d681519b7c756f539cfff32b4b9` | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `BNS-V2.clar` | **Stub written for the corpus.** The two maps and the signatures of the three functions read by `zonefile-resolver` are copied from the real BNS-V2; `can-resolve-name` is simplified and two `stub-*` functions serve the tests. | derived from Trust-Machines/BNS-V2 | MIT ([licence](LICENSES/LICENSE-Trust-Machines-BNS-V2)) |
| `sbtc-withdrawal.clar` (+ `.json`) | **Stub written for the corpus**, at the identifier `SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal`. It keeps the signature of `initiate-withdrawal-request`, the only function that `bond-treasury-1` calls, and copies no code of the sBTC contract (GPL-3.0, not redistributed here): a request locks `amount + max-fee` of the caller through the protocol functions of the embedded `sbtc-token` and is recorded in the embedded `sbtc-registry`, which grant this identifier the withdrawal role; `stub-accept` and `stub-reject` play the signers' verdict. The port of the treasury is compiled against it (`dependencies` of `esbee-bond-staker/lucid.json`). `lucidc deps add` fetches the deployed source (since v0.15), which stays out of the repository: it is GPL-3.0 (stacks-network/sbtc), and the scenarios need `stub-accept` and `stub-reject`, the signers that the simnet does not have. | written for the corpus | — |

`sim-helpers/` contains twelve small test contracts written for the corpus: commissions, proposals and an extension, and, for the Esbee DAO system, three pox-5 signer managers (`bond-manager-a` and `bond-manager-b`, which differ in code so that their code hashes differ, and `bond-manager-callback`, which calls `sync-rewards` back from inside `validate-stake!`).

## Excluded

| Candidate | Reason |
|---|---|
| sBTC (`stacks-sbtc/sbtc`) and boot contracts of `stacks-network/stacks-core` | GPL-3.0, not a permissive licence |
| `nft-marketplace` (hirosystems/platform-template-nft-marketplace-dapp, MIT; also in the cookbook) | Copy of `tiny-market` from clarity-lang/book, under CC-BY-SA-4.0: non-permissive origin. Ported, then removed. |
| Full BNS-V2 | 1,879 lines, beyond the size range; `zonefile-resolver` replaces it |

Consequence: the corpus contains no AMM, and none of the sBTC protocol contracts; it has, since December 7, 2026, a pool that stakes sBTC (the Esbee DAO system, CC0-1.0), whose simnet uses the sBTC contracts that Clarinet embeds and a stub for `sbtc-withdrawal`.

## Reproducing

One command replays everything, in about 20 seconds:

```bash
cargo build --release --locked           # once
npm ci --prefix tests                    # once
npm run test:corpus --prefix tests       # or: corpus/check.sh
```

It is part of `npm test --prefix tests`. It chains four steps, which can also be run one by one from `corpus/`:

```bash
./compile-all.sh                               # recompiles the fourteen ports for Clarity 7 (epoch 4.1)
node equivalence.mjs [suite]                   # ten simnet scenarios, original (original epoch) against port (4.1), and ABI
repro/replay.sh --check                        # reproductions, compared with repro/outputs-v0.8.txt
python3 -I metrics.py --detail --sizes --before metrics-v0.7.txt
```

The compiler is `target/release/lucidc`; `LUCIDC=/path` selects another one. The four scenarios of the Esbee DAO system (`esbee-lifecycle`, `esbee-early`, `esbee-bridge`, `esbee-dao`) also compare the final balances of every token, sBTC and the receipts included. `node_modules` is a link to `../tests/node_modules` (Clarinet SDK 4.2.0), which `check.sh` creates if it is missing. `metrics-v0.7.txt` keeps the corpus measurements before migration. The simnet projects and the full log (`sim/equivalence.log`) are written to `sim/`, outside the repository.
