# Deploying on testnet

Lucid writes one Clarity for every network: a source names the contracts it calls by their mainnet ids, and Clarinet replaces them with their testnet ids when it publishes on testnet. This page says which ids Clarinet replaces by itself, what to add to `Clarinet.toml` for the others, the one edit that the SIP traits need, and the addresses of the contracts on both networks. It describes Clarinet 4.2.0, the version that the compiler validates with.

## Write the mainnet ids

```lucid
import pox_5 from 'SP000000000000000000002Q6VF78.pox-5;
import sbtc_token from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token;
import sbtc_withdrawal from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal;
import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;

contract Pool {
    readonly fn bond_spacing(): uint {
        return pox_5.bond_period_to_burn_height(1) - pox_5.bond_period_to_burn_height(0);
    }

    readonly fn burn_header(height: uint): Buff<32>? {
        return sbtc_withdrawal.get_burn_header(height);
    }

    public fn deposit(sats: uint): Result<bool, uint> {
        return sbtc_token.transfer(sats, tx.sender, contract.self, none);
    }

    public fn pay(token: Trait<Fungible>, amount: uint, to: principal): Result<bool, uint> {
        return token.transfer(amount, tx.sender, to, none);
    }
}
```

The compiler knows `pox-5`, `sbtc-token` and the SIP-010 trait ([The contracts that Clarinet provides](contracts.md#the-contracts-that-clarinet-provides)); `sbtc-withdrawal` is a [dependency](project.md#dependencies) of `lucid.json`, given by its mainnet source, which `lucidc deps add` fetches. `lucidc build` validates the contract in the simnet of Clarinet, which holds the mainnet contracts. A testnet id is not there, and the build fails:

```lucid error
import sbtc_token from 'SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1.sbtc-token;

contract Balance {
    readonly fn balance_of(who: principal): Result<uint, uint> {
        return sbtc_token.get_balance(who);
    }
}
```

```text
Balance.luc:5:16: error: generated contract: use of unresolved contract 'SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1.sbtc-token'
 5 |         return sbtc_token.get_balance(who);
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

## What Clarinet replaces by itself

Keep `lucid.json` in a Clarinet project, with `"out_dir": "contracts"` ([Build outputs](project.md#build-outputs)): `Clarinet.toml` lists the contracts that `lucidc build` writes there, and `settings/Testnet.toml` holds the mnemonic of your deployer. Then:

```bash
lucidc build
clarinet deployments generate --testnet --manual-cost
clarinet deployments apply --testnet
```

The second command writes the plan, `deployments/default.testnet-plan.yaml` (`--manual-cost` leaves the fees to set in the plan; `--low-cost`, `--medium-cost` and `--high-cost` estimate them on the network); the third publishes it. In the Clarity it publishes, Clarinet replaces by itself:

- the boot address `SP000000000000000000002Q6VF78` with `ST000000000000000000002AMW42H`, in the code, not in comments and strings. The plan does not show it.
- `sbtc-token`, `sbtc-registry` and `sbtc-deposit` at `SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4` with the same contracts at `SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1`. The plan lists those that a contract names, under `contract-remaps`.

On mainnet, Clarinet publishes the Clarity as it is: the ids are already those of the network.

## The other contracts

List every other contract that the sources call as a requirement of the Clarinet project, the SIP traits included: Clarinet does not embed them. On testnet, Clarinet publishes a copy of a requirement under your deployer, unless `[remaps]` gives its testnet id. A copy of `sbtc-withdrawal` would not be the contract of sBTC, and Clarinet refuses to publish it anyway (`cannot publish Clarity 3 in epoch 4.1`): give its testnet id. For the contract above, `Clarinet.toml` holds:

```toml
[[project.requirements]]
contract_id = "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard"

[[project.requirements]]
contract_id = "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal"

[remaps]
"SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal" = { testnet = "SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1.sbtc-withdrawal" }
```

and the plan lists:

```yaml
contract-remaps:
  SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token: SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1.sbtc-token
  SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal: SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1.sbtc-withdrawal
```

A remap replaces the id wherever it is written, comments and strings included. The boot address needs none; with one, its comments and strings are replaced too. Clarinet reads the testnet source of each remap to compare it with the mainnet one, and only warns when it cannot reach the network; it fetches the source of a requirement that its cache, `.cache/requirements`, does not hold yet.

## The SIP traits

No SIP-009, SIP-010 or SIP-013 trait is deployed on testnet since it started again from a new genesis in August 2026: the testnet ids that their documents give answer 404. So Clarinet publishes a copy of each trait that a contract uses, under your deployer, and points your contracts at it. The plan holds:

```yaml
    - transaction-type: requirement-publish
      contract-id: SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard
      remap-sender: ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM
```

with your deployer in place of `ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM`. That transaction ends with `clarity-version: 1`, the version of the mainnet trait, which Clarinet 4.2.0 refuses to publish at epoch 4.1, that of the testnet: `cannot publish Clarity 1 in epoch 4.1`. Write `clarity-version: 7` there, then publish the plan as it is on disk:

```bash
clarinet deployments apply --testnet --use-on-disk-deployment-plan
```

The four traits that the compiler ships check under Clarity 7.

## Addresses

| Contracts | Mainnet | Testnet | Source |
|---|---|---|---|
| The 14 boot contracts: `pox-5`, `bns`, `signers`… | `SP000000000000000000002Q6VF78` | `ST000000000000000000002AMW42H` | The Stacks API of each network serves them at these addresses |
| sBTC: `sbtc-token`, `sbtc-registry`, `sbtc-deposit`, `sbtc-withdrawal`, `sbtc-bootstrap-signers` | `SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4` | `SN3VMHXEN64ZZF71JQ5VESXDWTR301XTTXGF4J8F1` | [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/blob/v4.2.0/components/clarity-repl/src/repl/boot/mod.rs#L53-L54), `SBTC_TESTNET_ADDRESS` and `SBTC_MAINNET_ADDRESS`; the testnet API serves the five contracts |
| SIP-009: `nft-trait` | `SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9` | none; [SIP-009](https://github.com/stacksgov/sips/blob/14584fd0f3510d2fba4337f5e8802bd7f9230d97/sips/sip-009/sip-009-nft-standard.md) gives `ST1NXBK3K5YYMD6FD41MVNP3JS1GABZ8TRVX023PT`, gone with the old testnet | [Provenance](../src/traits/SOURCES.md) |
| SIP-010: `sip-010-trait-ft-standard` | `SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE` | none; [SIP-010](https://github.com/stacksgov/sips/blob/14584fd0f3510d2fba4337f5e8802bd7f9230d97/sips/sip-010/sip-010-fungible-token-standard.md) gives `ST1NXBK3K5YYMD6FD41MVNP3JS1GABZ8TRVX023PT`, gone | [Provenance](../src/traits/SOURCES.md) |
| SIP-013: `sip013-semi-fungible-token-trait`, `sip013-transfer-many-trait` | `SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V` | none; [SIP-013](https://github.com/stacksgov/sips/blob/14584fd0f3510d2fba4337f5e8802bd7f9230d97/sips/sip-013/sip-013-semi-fungible-token-standard.md) gives `STDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTJTTH7YB`, gone | [Provenance](../src/traits/SOURCES.md) |

The testnet id of a contract cannot be computed from its mainnet id, as the two addresses do not share a key in general: it is found where the contract is deployed.
