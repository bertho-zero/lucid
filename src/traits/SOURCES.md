# The SIP traits shipped with the compiler

The compiler knows these traits at their mainnet identifiers and gives their sources to Clarinet when a contract names one (v0.15): a project declares no dependency for them ([The contracts that Clarinet provides](../../docs/contracts.md#the-contracts-that-clarinet-provides)). Each `.clar` file is the source of the contract published on Stacks mainnet, byte for byte, as `https://api.hiro.so/v2/contracts/source/ADDRESS/NAME` returns it; the `.json` beside it gives its epoch and its version of Clarity, as the interface of the contract does (`/v2/contracts/interface/ADDRESS/NAME`), in the form that Clarinet keeps beside a requirement.

**Licence.** The SIP documents that define these traits are made available under the terms of the Creative Commons CC0 1.0 Universal licence (CC0-1.0), their section "License and Copyright", in [stacksgov/sips](https://github.com/stacksgov/sips) at `14584fd0f3510d2fba4337f5e8802bd7f9230d97`.

| File | Trait | Contract | Published | Epoch, Clarity | SIP |
|---|---|---|---|---|---|
| `SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.clar` | `nft-trait` | `SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait` | block 7689, transaction `0x80eb693e5e2a9928094792080b7f6d69d66ea9cc881bc465e8d9c5c621bd4d07` | 2.0, Clarity 1 | SIP-009, `sips/sip-009/sip-009-nft-standard.md` |
| `SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.clar` | `sip-010-trait` | `SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard` | block 16733, transaction `0x99e01721e57adc2c24f7d371b9d302d581dba1d27250c7e25ea5f241af14c387` | 2.0, Clarity 1 | SIP-010, `sips/sip-010/sip-010-fungible-token-standard.md` |
| `SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait.clar` | `sip013-semi-fungible-token-trait` | `SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait` | block 66515, transaction `0x7e9d8bac5157ab0366089d00a40a2a83926314ab08807ab3efa87ebc96d9e20a` | 2.05, Clarity 1 | SIP-013, `sips/sip-013/sip-013-semi-fungible-token-standard.md` |
| `SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait.clar` | `sip013-transfer-many-trait` | `SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait` | block 66515, transaction `0x88457278a61b7e59c8a19704932eebb7b46817e0bbd3235436a1d72c956db19c` | 2.05, Clarity 1 | SIP-013, same document |

The SIP-009 and SIP-010 files were, until v0.15, the copies in `examples/standards/`, byte-identical. None of these traits is deployed on the testnet that started again from a new genesis in 2026: Clarinet republishes a requirement under the deployer of a testnet deployment.
