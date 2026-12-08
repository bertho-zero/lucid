# The examples

| Lucid source | What the contract shows |
|---|---|
| [Marketplace.luc](../examples/Marketplace.luc) | Fixed-price purchase paid in Clarity Coin. The contract propagates the result of the delivery. |
| [ClarityCoin.luc](../examples/ClarityCoin.luc) | Fungible token. The deployer can mint units. The transfer accepts an optional memo of at most 34 bytes. |
| [Collectible.luc](../examples/Collectible.luc) | NFT with sequential identifiers. Each call to `mint()` gives a new NFT to the immediate caller. The holder can transfer it, publish a listing, change its price or cancel it. Cancellation reads the listing with `?? return`. |
| [AssetReader.luc](../examples/AssetReader.luc) | `inspect(ft, nft, who, id)` takes two contracts as parameters and returns the balance of `who` and the owner, if any, of NFT `id`. |
| [Token.luc](../examples/Token.luc) | Token with capped supply, a counter per recipient and error propagation with `?`. |
| [Fallback.luc](../examples/Fallback.luc) | Lazy fallback value with `??`, and rollback of writes when a public function returns an error. |

The sources used for the comparison are recorded in the [provenance of the examples](../examples/standards/SOURCES.md), and the SIP traits that the examples implement, which the compiler ships, in [src/traits/SOURCES.md](../src/traits/SOURCES.md). The six files in [`examples/clarity/`](../examples/clarity/) are the outputs of the binary for Clarity 7. The sale between Collectible and Marketplace is walked through in [examples/SALE.md](../examples/SALE.md).

## Cost of the Clarity Coin transfer

Measurements of `runtime` cost units with Clarinet 4.2.0, taken when the editions targeted epochs 4.0 and 4.1: both gave the same values. The equal-size measurement adds a comment to each compiled output to reach 2,328 bytes, the size of the reference contract of the Stacks Cookbook. The delivered output goes from 1,332 to 1,367 bytes.

| Memo | v0.3 delivered | v0.4 delivered | v0.3 at equal size | v0.4 at equal size |
|---|---:|---:|---:|---:|
| Absent | 3,798 | 3,833 | 4,794 | 4,794 |
| Present, 34 bytes | 4,072 | 4,154 | 5,068 | 5,115 |

Since v0.8, the delivered output has the same AST as the Cookbook contract and measures 1,344 bytes. At equal size, the 17 scenarios have exactly the costs of the original at epoch 4.1, for every measured dimension: 4,754 without a memo and 5,028 with a 34-byte memo. The delivered output, shorter because it has no comments, gives 3,770 and 4,044.

To reproduce, run `node tests/costs.mjs measurements.json` from the root of each edition, with its dependencies installed. The set of SIP-010 scenarios still compares events, responses, circulating supply and balances with the Cookbook contract.
