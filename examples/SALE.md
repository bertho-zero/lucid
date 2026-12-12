# Selling an NFT for Clarity Coin

The sale combines the SIP-009 collection `.collectible` and the SIP-010 token `.clarity-coin` of the same deployer. The price is expressed in the smallest unit of Clarity Coin. The token has six decimals, so 25 CC is `u25000000`.

## Listing and buying

1. The owner calls `.collectible list-for-sale(id, price)`. The owner keeps the NFT. The contract returns an offer containing `seller`, `price` and `revision`. Every new listing, even at the same price, creates a distinct revision.
2. The buyer's wallet reads `.collectible get-listing(id)`. It shows the buyer the seller, the NFT and the price, and keeps the offer it showed.
3. The buyer calls `.marketplace buy(id, offer)` directly, with that exact offer. The contract pays the seller, then asks the collection for delivery. The collection checks the offer, transfers the NFT and removes the listing. The seller receives the whole price.

The seller can cancel an offer with `.collectible cancel-sale(id, revision)`. A successful direct SIP-009 transfer also clears the listing. If the NFT later comes back to the seller, the seller must publish a new offer.

The excerpt below works with the Clarinet SDK in a simnet where the contracts are deployed and the wallets funded. `seller` and `buyer` are wallet addresses of that simnet.

```js
import assert from 'node:assert/strict';
import { Cl } from '@stacks/transactions';

const id = Cl.uint(1);
const published = simnet.callPublicFn('collectible', 'list-for-sale', [id, Cl.uint(25_000_000)], seller);
assert.equal(published.result.type, 'ok');

const offer = simnet.callReadOnlyFn('collectible', 'get-listing', [id], buyer).result;
assert.equal(offer.type, 'some');
const purchase = simnet.callPublicFn('marketplace', 'buy', [id, offer.value], buyer);
assert.deepEqual(purchase.result, Cl.ok(Cl.bool(true)));
```

## Why the offer belongs to the collection

The collection holds the NFT and the only copy of the listing. The owner publishes their consent under their identity as immediate caller. The delivery function requires a call from the `.marketplace` contract, checks the buyer and compares the whole offer with the recorded one. The native transfer checks ownership of the NFT. The purchase accepts direct calls from the buyer. The payment contract, the collection and the marketplace are fixed by their names under the same deployer.

The collection and the marketplace import `Quote` from [Sale.luc](types/Sale.luc). The `revision` field tells apart two successive offers at the same price. The contracts and the demonstration balances are deployed on simnet.

## Reproducing and examining the rollback

From the repository root, install the test dependencies and put Clarinet 4.3.0 in the `PATH`. The command creates a fresh simnet for Clarity 7 at epoch 4.1 (the only target since v0.8), compiles the manifest `lucid.json` with `lucidc build` and, when a path is given, writes a JSON report there.

```bash
npm ci --prefix tests
node tests/marketplace.mjs sale-report.json
```

The test lists NFT 1 at 25 CC, cancels offer 1, then lists offer 2 at the same price. A buyer holding 100 CC submits offer 1. The trace records the provisional transfer of 25 CC and its `(ok true)` return. The collection then returns `(err u403)`. The reads that follow find 100 CC with the buyer, 0 with the seller, the NFT with the seller and offer 2 open. The receipt of the refused purchase contains zero events. The trace distinguishes the attempted transfer from the effects finally committed.

The same buyer then submits offer 2. The remaining 75 CC, the seller's 25 CC, the new owner and the removal of the offer are checked. The two committed events are the Clarity Coin transfer, then the NFT transfer. The suite also covers insufficient funds, wrong terms, revocation by direct transfer and two purchases of the same NFT in the same block.

## Marketplace and collection error codes

| Code | Meaning |
|---|---|
| 101 | The caller of the SIP-009 transfer must be the sending account. |
| 400 | Only the owner can list, and only the seller of the listing can cancel it. |
| 401 | A listing requires a positive price. |
| 402 | No listing to cancel. |
| 403 | Offer missing, revision out of date or different terms. |
| 404 | Only the marketplace contract can request delivery. |
| 405 | The recipient of the delivery must match the signer of the purchase. |
| 410 | The buyer must call the marketplace directly. |
| 411 | The seller and the buyer must be different. |
| 412 | The price submitted by the buyer must be positive. |

Token errors are propagated, in particular `(err u1)` for an insufficient balance. The balances shown are in CC.
