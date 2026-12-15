# The examples

Contracts written in Lucid, each compiled into [`examples/clarity/`](../examples/clarity/) and tested; `lucidc new` starts a project from them.

| Lucid source | What the contract shows |
|---|---|
| [Marketplace.luc](../examples/Marketplace.luc) | Fixed-price purchase paid in Clarity Coin. The contract propagates the result of the delivery. |
| [ClarityCoin.luc](../examples/ClarityCoin.luc) | Fungible token. The deployer can mint units. The transfer accepts an optional memo of at most 34 bytes. |
| [Collectible.luc](../examples/Collectible.luc) | NFT with sequential identifiers. Each call to `mint()` gives a new NFT to the immediate caller. The holder can transfer it, publish a listing, change its price or cancel it. Cancellation reads the listing with `?? return`. |
| [AssetReader.luc](../examples/AssetReader.luc) | `inspect(ft, nft, who, id)` takes two contracts as parameters and returns the balance of `who` and the owner, if any, of NFT `id`. |
| [Token.luc](../examples/Token.luc) | Token with capped supply, a counter per recipient and error propagation with `?`. |
| [Fallback.luc](../examples/Fallback.luc) | Lazy fallback value with `??`, and rollback of writes when a public function returns an error. |
| [Dao.luc](../examples/Dao.luc) | A DAO that keeps its powers in one contract: it runs each proposal once, as itself, for itself or for one of its extensions, and its deployer starts it with a first proposal. A trait declared in the contract, a trait parameter, `as contract` with all the assets of the DAO. |
| [Council.luc](../examples/Council.luc) | An extension of the DAO whose members submit proposals, the members being the DAO's to set. A member is the immediate caller, `contract.caller`, not `tx.sender`: a contract that a member is led to call cannot submit in the member's name. A contract and its trait imported together. |
| [Bootstrap.luc](../examples/Bootstrap.luc) | The first proposal of the DAO: it enables the council and makes the deployer its first member. |
| [Vault.luc](../examples/Vault.luc) | A vault of STX that issues shares, each worth an equal part of the STX that it holds, its rounding in its own favour. Its arithmetic is imported from `lib/Math.luc`, a module of `min`, `max`, `div_up`, `mul_div_down` and `mul_div_up`, each copied into the contract that uses it. Its test file states the rounding of these functions, and that a deposit withdrawn at once pays back no more than it deposited. |

The contracts that the examples are compared with are recorded in the [provenance of the examples](../examples/standards/SOURCES.md), and the SIP traits that the examples implement, which the compiler ships, in [src/traits/SOURCES.md](../src/traits/SOURCES.md). The files in [`examples/clarity/`](../examples/clarity/) are the outputs of the compiler. `lucidc new` starts a project from these examples ([Starting a project](project.md#starting-a-project)). The sale between Collectible and Marketplace is walked through in [examples/SALE.md](../examples/SALE.md).

The cost of the Clarity Coin transfer, compared with the contract of the Stacks Cookbook, is measured in [How Lucid is verified](verification.md#cost-of-the-clarity-coin-transfer).
