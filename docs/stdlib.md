# Standard library: STX, context, blocks, encoding, lists and value methods

Added in v0.8. The common primitives of Clarity are written in Lucid, without a `clarity` block or `clarity::`. Since v0.12, so are the blocks read at a height and the consensus encoding: no active primitive of Clarity 7 needs a `clarity` block any more.

```lucid
contract Tips {
    const ERR_ALREADY_TIPPED = err(100u);
    map tips: Map<principal, { amount: uint, height: uint }>;
    state tippers: uint = 0u;

    public fn tip(amount: uint): Result<uint, uint> {
        require(tips[tx.sender].is_none(), ERR_ALREADY_TIPPED);
        stx.transfer(amount, tx.sender, contract.self)?;
        tips[tx.sender] = { amount: amount, height: block.height };
        tippers += 1u;
        return ok(stx.balance_of(contract.self));
    }

    readonly fn tip_of(who: principal): uint {
        return tips[who]!.amount;
    }

    readonly fn summary(who: principal): List<uint, 3> {
        return [tippers, stx.balance_of(who), block.burn_height];
    }
}
```

```clarity
(define-public (tip (amount uint))
  (begin
    (asserts! (is-none (map-get? tips tx-sender)) ERR_ALREADY_TIPPED)
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set tips tx-sender { amount: amount, height: stacks-block-height })
    (var-set tippers (+ (var-get tippers) u1))
    (ok (stx-get-balance current-contract))))

(define-read-only (tip-of (who principal))
  (get amount (unwrap-panic (map-get? tips who))))

(define-read-only (summary (who principal))
  (list (var-get tippers) (stx-get-balance who) burn-block-height))
```

## Context roots: `stx`, `contract`, `block`, `chain`, `tx`

The "Clarity" column gives the first Clarity version that has the primitive. All of them exist in Clarity 7, the compiler's target. The compiler reads availability from the registry and refuses a form that is absent from the target, with a message of the form `` `block.time` (`stacks-block-time`) is unavailable in Clarity 3 ``.

| Lucid form | Generated Clarity | Clarity | Result |
|---|---|---:|---|
| `stx.transfer(amount, sender, recipient)` | `(stx-transfer? amount sender recipient)` | 1 | `Result<bool, uint>` |
| `stx.transfer_memo(amount, sender, recipient, memo)` | `(stx-transfer-memo? amount sender recipient memo)` | 2 | `Result<bool, uint>`, `memo: Buff<34>` |
| `stx.burn(amount, sender)` | `(stx-burn? amount sender)` | 1 | `Result<bool, uint>` |
| `stx.balance_of(who)` | `(stx-get-balance who)` | 1 | `uint` |
| `stx.account(who)` | `(stx-account who)` | 2 | `{ locked: uint, unlock_height: uint, unlocked: uint }` |
| `stx.liquid_supply` | `stx-liquid-supply` | 1 | `uint` |
| `contract.self` | `current-contract` | 4 | `principal` of the contract |
| `contract.caller` | `contract-caller` | 1 | `principal` |
| `contract.of(t)` | `(contract-of t)` | 1 | `principal`; `t` is a `Trait<I>` parameter |
| `block.height` | `stacks-block-height` | 3 | `uint` |
| `block.time` | `stacks-block-time` | 4 | `uint`, seconds |
| `block.burn_height` | `burn-block-height` | 1 | `uint` |
| `block.tenure_height` | `tenure-height` | 3 | `uint` |
| `chain.id` | `chain-id` | 2 | `uint` |
| `chain.is_mainnet` | `is-in-mainnet` | 2 | `bool` |
| `chain.is_regtest` | `is-in-regtest` | 1 | `bool` |
| `tx.sender` | `tx-sender` | 1 | `principal` |
| `tx.sponsor` | `tx-sponsor?` | 2 | `principal?` |

Members have a single spelling, in snake_case, like the methods of tokens: `block.burnHeight` is refused with `` `block.burnHeight`: write `block.burn_height` (the standard library is written one way only, in snake_case) ``. An unknown member, a value that is called (`block.height()`), a function without arguments (`stx.balance_of`) or a wrong number of arguments produce a Lucid diagnostic that names the expected form or lists the forms of the root, for example `` `stx.transfer` expects 3 arguments (amount, sender, recipient), found 2 ``.

Blocks read at a height (`block.info(h).time`…) are described in [Blocks read at a height](#blocks-read-at-a-height).

`tx`, `contract`, `stx`, `block` and `chain` are reserved as roots: a declaration, a parameter, a binding or a contract imported by name with that name is refused at the position of the name (see the [collision table](naming.md#collisions-detected-before-clarinet)). Tuple fields are not affected (`entry.block`, `{ stx: 1u }`). To publish such a name, write `@name("block") state block_count: uint = 0;`, or for a parameter `@name("tx") raw_tx: Buff<1024>`, which the message gives since v0.14 (`` `tx` is a reserved root of Lucid (tx.sender, tx.sponsor), not a name. To publish `tx`, write @name("tx") before the parameter, which takes a Lucid name: for example `@name("tx") tx_value` ``); unlike `state` and `from`, a root stays reserved, since `tx.sender` would otherwise be ambiguous; `` `block` `` between backticks designates an ordinary name, distinct from the root, for example one defined in a `clarity` block. **Migration**: rename functions, variables and bindings named `stx`, `block` or `chain`.

## Blocks read at a height

Added in v0.12. A block other than the current one is read one property at a time, under the root `block`: the family of the Clarity function, called with a height, then the property, written as in Clarity with each `-` turned into `_`. Each read is one Clarity call, with the height evaluated at that call, and returns an optional: `none` when the block cannot be read.

```lucid
contract PriceFeed {
    const OWNER = tx.sender;
    const ERR_NOT_OWNER = err(100);
    const ERR_STALE = err(101);
    const ERR_NO_BLOCK = err(102);
    const MAX_AGE = 3600;

    state price: uint = 0;
    state written_at: uint = 0;

    public fn set_price(p: uint): Result<bool, uint> {
        require(tx.sender == OWNER, ERR_NOT_OWNER);
        price = p;
        written_at = block.height;
        return ok(true);
    }

    // The price is fresh if the block that wrote it is less than an hour old.
    readonly fn fresh_price(): Result<uint, uint> {
        let at = block.info(written_at).time ?? return ERR_NO_BLOCK;
        require(block.time - at <= MAX_AGE, ERR_STALE);
        return ok(price);
    }

    readonly fn seed(h: uint): Buff<32>? { return block.tenure_info(h).vrf_seed; }
    readonly fn bitcoin_header(bh: uint): Buff<32>? { return block.burn_info(bh).header_hash; }
}
```

```clarity
(define-read-only (fresh-price)
  (let ((at (unwrap! (get-stacks-block-info? time (var-get written-at)) ERR_NO_BLOCK)))
    (asserts! (<= (- stacks-block-time at) MAX_AGE) ERR_STALE)
    (ok (var-get price))))

(define-read-only (seed (h uint))
  (get-tenure-info? vrf-seed h))

(define-read-only (bitcoin-header (bh uint))
  (get-burn-block-info? header-hash bh))
```

| Lucid form | Generated Clarity | Clarity | Result |
|---|---|---:|---|
| `block.info(h).id_header_hash` | `(get-stacks-block-info? id-header-hash h)` | 3 | `Buff<32>?`, the index block hash, unique across forks |
| `block.info(h).header_hash` | `(get-stacks-block-info? header-hash h)` | 3 | `Buff<32>?`, the hash of the block header, which the same block keeps in two forks |
| `block.info(h).time` | `(get-stacks-block-info? time h)` | 3 | `uint?`, the time of the Stacks block, in seconds |
| `block.tenure_info(h).time` | `(get-tenure-info? time h)` | 3 | `uint?`, the time of the Bitcoin block that started the tenure of block `h` |
| `block.tenure_info(h).vrf_seed` | `(get-tenure-info? vrf-seed h)` | 3 | `Buff<32>?` |
| `block.tenure_info(h).burnchain_header_hash` | `(get-tenure-info? burnchain-header-hash h)` | 3 | `Buff<32>?`, the Bitcoin block that selected the tenure |
| `block.tenure_info(h).miner_address` | `(get-tenure-info? miner-address h)` | 3 | `principal?` |
| `block.tenure_info(h).miner_spend_winner` | `(get-tenure-info? miner-spend-winner h)` | 3 | `uint?`, satoshis spent by the winning miner |
| `block.tenure_info(h).miner_spend_total` | `(get-tenure-info? miner-spend-total h)` | 3 | `uint?`, satoshis spent by all the miners |
| `block.tenure_info(h).block_reward` | `(get-tenure-info? block-reward h)` | 3 | `uint?`, once the reward has matured |
| `block.burn_info(bh).header_hash` | `(get-burn-block-info? header-hash bh)` | 2 | `Buff<32>?` |
| `block.burn_info(bh).pox_addrs` | `(get-burn-block-info? pox-addrs bh)` | 2 | `{ addrs: List<{ hashbytes: Buff<32>, version: Buff<1> }, 2>, payout: uint }?` |
| `block.burn_info(bh).pox_addrs.payout` | `(get payout (get-burn-block-info? pox-addrs bh))` | 2 | `uint?`: a field read through the optional, as `m[k].field` |

The height is a `uint`: a literal without suffix is one there (`block.info(10).time` gives `u10`). The properties and their types come from the registry ([primitives.json](../src/primitives.json), `properties`), which the test suite checks against the Clarinet documentation. A property of another family, a misspelled one or one written in camelCase is refused at its position, with the properties of the family and where the property is read: `` `miner_address` is not a property of `block.info(height)`; properties: header_hash, id_header_hash, time; it is read on `block.tenure_info(height).miner_address` ``.

**`block.info(h)` alone is not a value.** Clarity reads one property at a time, and charges each read: a form that seemed to read a whole record once would hide that. The family without a property is refused, even bound by `let` or given as an argument:

<!-- lucid program Feed.luc
contract Feed {
    readonly fn info(h: uint): uint {
        let x = block.info(h);
        return 0;
    }
}
-->
```text
Feed.luc:3:17: error: `block.info(height)` is not a value: Clarity reads one property at a time, and charges each read. Write `block.info(height).time`; properties: header_hash, id_header_hash, time
 3 |         let x = block.info(h);
   |                 ^^^^^
```

Each property read is one call: two properties of the same block are two calls, and the height is evaluated twice. In epoch 4.1 (`costs-5`), a call of `get-stacks-block-info?` or `get-tenure-info?` costs 6,321 runtime units and one read; a call of `get-burn-block-info?`, 96,479.

### What can be read

These facts were read in stacks-core 4.1.0 and run in simnet (Clarinet 4.2.0, epoch 4.1); [tests/blocks.mjs](../tests/blocks.mjs) runs each property.

- **The current block is never readable.** `block.info(h)` and `block.tenure_info(h)` read only the blocks before the current one: `none` whenever `h` is `block.height` or more, or above 2^32 - 1. In the transaction that writes `written_at = block.height`, `block.info(written_at).time` is therefore `none`; one block later, it is the time of that block. The time of the current block is `block.time`; the last readable block is `block.height - 1`. The `unreadable-height` warning reports `block.info(block.height)` and its equivalents, a pattern found in 52 mainnet contracts, where it always gives `none` (often hidden by a default of 0).
- **Bitcoin blocks are readable up to the current one.** `block.burn_info(bh)` reads any Bitcoin height that the node knows on the fork of the current block, `block.burn_height` included; a later height gives `none`.
- **Two clocks.** `block.info(h).time` is the time of the Stacks block header, set by its miner: the signers check that it is later than the time of the previous block and at most 15 seconds ahead of their own clocks. `block.tenure_info(h).time` is the time of the Bitcoin block that started the tenure of block `h`, which does not increase with each tenure and is accurate only to about two hours. The two differ (in simnet, by 10 seconds for the same block). The historical `get-block-info? time` (Clarity 1 and 2) read the Bitcoin time: its exact equivalent is `block.tenure_info(h).time`.
- **The block reward matures.** `block.tenure_info(h).block_reward` is `none` until the reward of the tenure has matured: at least 101 Stacks blocks in the past on mainnet (in simnet, `none` 99 blocks back, readable 105 blocks back).
- **`miner_spend_winner` does not run in simnet.** In the simnet of Clarinet 4.2.0, reading it stops the call with an internal error (`no winning burnchain token spend record for block`); the suite types and compiles it, and does not run it.
- **Three kinds of height.** `block.height` counts Stacks blocks, `block.tenure_height` counts tenures, `block.burn_height` counts Bitcoin blocks. `block.info` and `block.tenure_info` take a Stacks block height, `block.tenure_info` included: it is the tenure *of* block `h`, not tenure number `h`. `block.burn_info` takes a Bitcoin block height. On mainnet the three diverge, a tenure holding several Stacks blocks; in simnet they advance together, one tenure per block, so that a test does not reveal a height of the wrong kind. The `height-domain` warning reports the clear cases.
- **`at-block` no longer exists** in Clarity 7, and `id_header_hash`, which the Clarity documentation still presents as the value to pass to it, mostly served that use on mainnet (431 of the 442 contracts that read it also call `at-block`).
- **A function named like a property.** Clarity's sort of the definitions of a contract takes any word of a function body for a reference to the definition of that name, the name of a property included: a function `time` that reads `block.info(h).time` is refused by Clarinet as recursive (`detected interdependent functions (time)`). Name it otherwise (`block_time`).

## Consensus encoding

Added in v0.12. `from_consensus_buff<T>(b)` decodes the buffer `b` (SIP-005, the consensus serialization of Clarity) into a value of type `T`, and `to_consensus_buff(x)` encodes `x`. The type to decode is written once, in Lucid, between angle brackets; a struct gives its tuple.

```lucid
contract SignedOrder {
    const SIGNER = 0x02c4b5eacb71a27be633ed970dcbc41c00440364bc04ba38ae4683ac24e708bf33;
    const ERR_BAD_SIGNATURE = err(300);
    const ERR_BAD_PAYLOAD = err(301);
    const ERR_EXPIRED = err(302);
    const ERR_REPLAY = err(303);

    struct Order { user: principal, amount: uint, expiry: uint, nonce: uint }

    map filled: Map<uint, bool>;

    // The signature covers the bytes received; the replay guard, the nonce of the order.
    public fn fill(payload: Buff<300>, signature: Buff<65>): Result<uint, uint> {
        require(clarity::secp256k1_verify(clarity::sha256(payload), signature, SIGNER), ERR_BAD_SIGNATURE);
        let order = from_consensus_buff<Order>(payload) ?? return ERR_BAD_PAYLOAD;
        require(block.height <= order.expiry, ERR_EXPIRED);
        require(filled[order.nonce].is_none(), ERR_REPLAY);
        filled[order.nonce] = true;
        return ok(order.amount);
    }

    readonly fn encode(order: Order): Buff<232>? {
        return to_consensus_buff(order);
    }
}
```

```clarity
(define-public (fill (payload (buff 300)) (signature (buff 65)))
  (begin
    (asserts! (secp256k1-verify (sha256 payload) signature SIGNER) ERR_BAD_SIGNATURE)
    (let ((order (unwrap! (from-consensus-buff? { user: principal, amount: uint, expiry: uint, nonce: uint } payload) ERR_BAD_PAYLOAD)))
      (asserts! (<= stacks-block-height (get expiry order)) ERR_EXPIRED)
      (asserts! (is-none (map-get? filled (get nonce order))) ERR_REPLAY)
      (map-set filled (get nonce order) true)
      (ok (get amount order)))))

(define-read-only (encode (order { user: principal, amount: uint, expiry: uint, nonce: uint }))
  (to-consensus-buff? order))
```

| Lucid form | Generated Clarity | Clarity | Result |
|---|---|---:|---|
| `from_consensus_buff<T>(b)` | `(from-consensus-buff? T b)`, `T` in Clarity | 2 | `T?`; `b` is a buffer of at most 1,048,576 bytes |
| `to_consensus_buff(x)` | `(to-consensus-buff? x)` | 2 | `Buff<N>?`, `N` the largest encoding of a value of the type of `x` |

Unlike a type argument of TypeScript, `T` acts at run time: it is the schema that Clarity checks while decoding. `from_consensus_buff<uint?>(b)` is a `uint??`; where a `uint?` is expected, the type checker says that the form already returns an optional (`` `from_consensus_buff<T>` already returns a T?: write `from_consensus_buff<uint>(…)` ``). Without `<T>`, the form is refused with the spelling to write.

**Decoding is exact, with one exception.** Remaining bytes after the value, a missing field, a list, a string or a buffer longer than its bound, another type: `none`. A contract principal whose name is longer than 40 characters gives `none` since Stacks 4.1. **A field that the type does not have is dropped silently**: a buffer that encodes `{ user, amount, expiry, nonce, memo }` decodes into an `Order`, without `memo`. Two different buffers can therefore give the same value ([corpus/BACKLOG.md](../corpus/BACKLOG.md), D1):

- verify a signature on the bytes received (`clarity::sha256(payload)`), never on a re-encoding of the decoded value, which is not what was signed;
- do not key a replay guard on the bytes alone: a second buffer, with an extra field, passes it with the same content. Key it on what identifies the value once decoded (a nonce, as above), or on its canonical encoding, `to_consensus_buff(order)`. In [tests/blocks.mjs](../tests/blocks.mjs), the same order is filled twice through a guard on the hash of the bytes.

**A trait is not decoded.** `from_consensus_buff<Trait<I>>(b)` is refused by the compiler, and so is a type that holds a `Trait<I>`, in a list, a tuple, an optional, a `Result` or a struct. Clarity accepts the type, but returns `none` for every value that holds a contract (checked in simnet: a contract that implements the trait, one that does not, a standard principal, an unknown contract, and the same inside an optional, a tuple, a list and a `Result`; only `none`, `[]` and `err(…)` decode, as they hold no contract):

<!-- lucid program Feed.luc
contract Feed {
    interface oracle { fn price(id: uint): Result<uint, uint>; }
    readonly fn decode(b: Buff<200>): Trait<oracle>? {
        return from_consensus_buff<Trait<oracle>>(b);
    }
}
-->
```text
Feed.luc:4:16: error: `from_consensus_buff` cannot decode a Trait<I> (here `Trait<oracle>`): Clarity accepts the type, but returns none for every value that holds a contract. To decode a contract principal, write `from_consensus_buff<principal>(…)`
 4 |         return from_consensus_buff<Trait<oracle>>(b);
   |                ^^^^^^^^^^^^^^^^^^^
```

**The bound of an encoding.** `to_consensus_buff(x)` is a `Buff<N>?`, `N` being the largest encoding of a value of the type of `x`, as Clarity computes it: one byte for the type, then

| Type | Bytes after the type byte |
|---|---|
| `int`, `uint` | 16 |
| `bool` | 0 |
| `principal`, a contract, a `Trait<I>` | 150: version, hash, length and a contract name of up to 128 characters |
| `Buff<n>`, `Ascii<n>` | 4 + n |
| `Utf8<n>` | 4 + 4 × n |
| `List<T, n>` | 4 + n × (encoding of `T`) |
| tuple, struct | 4 + for each field: 1 + the length of its Clarity name + the encoding of its type |
| `T?` | the encoding of `T` (`none`: nothing) |
| `Result<T, E>` | the larger of the encodings of `T` and `E` |

`to_consensus_buff(1u)` is a `Buff<17>?`, a `{ user: principal, amount: uint, expiry: uint }` a `Buff<209>?`, an `Ascii<5>` a `Buff<10>?` (a value of 5 characters gives exactly 10 bytes). Where a part of the type is only a bound (a `clarity` block, the result of a Clarity dependency), `N` bounds the real one. Clarinet refuses a type whose encoding exceeds 1,048,571 bytes (the largest optional buffer), and an empty list `[]` whose element type is undetermined, which the type checker refuses too. The type checker computes `N` before Clarinet, so that the declared type of a function is checked in Lucid terms:

<!-- lucid program Feed.luc
contract Feed {
    struct Order { user: principal, amount: uint, expiry: uint }
    readonly fn make(user: principal): Order {
        return { user: user, amount: 1, expiry: 2 };
    }
    readonly fn encode(order: Order): Buff<200>? {
        return to_consensus_buff(order);
    }
}
-->
```text
Feed.luc:7:16: error: return type: `encode` is declared to return Buff<200>?, but this value is of type Buff<209>?
 7 |         return to_consensus_buff(order);
   |                ^^^^^^^^^^^^^^^^^^^^^^^^
```

`from_consensus_buff` and `to_consensus_buff` are reserved, like the roots: a declaration, a parameter, a binding or a contract imported by name cannot take these names (`` `to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the binding ``; for a parameter or a published declaration, since v0.14, the message gives the `@name` that publishes the name, as for a root). The qualified form ``clarity::`to-consensus-buff?`(x)`` remains, with the same type.

## Forcing a value: `x!`

| Lucid form | Generated Clarity | Clarity | Effect |
|---|---|---:|---|
| `x!` | `(unwrap-panic x)` | 1 | Content of `some(…)` or `ok(…)`. On `none` or `err(…)`, **the transaction aborts** with a runtime error. |

`x!` is a hard abort, not an exit: no error value is returned to the caller, the writes of the whole transaction are rolled back, and another contract that calls the function cannot catch the abort. Keep it for invariants ("this key necessarily exists"). For an expected case, prefer `x ?? return ERR`, `x?` or `x ?? default`.

The suffix is placed like `?`: `proposals[id]!.script`, `(if c { ok(1u) } else { err(2u) })!`, `x!!`. The token `!=` keeps priority: `x!=y` and `x != y` are the "not equal" comparison. To compare the forced value, write `x! == y` or `(x!) == y`; `x! != y` compares the forced value with "not equal". The sequence `!==` is refused with this advice.

## Value methods

| Lucid form | Generated Clarity | Clarity | Result |
|---|---|---:|---|
| `x.is_some()`, `x.is_none()` | `(is-some x)`, `(is-none x)` | 1 | `bool`, for an optional |
| `r.is_ok()`, `r.is_err()` | `(is-ok r)`, `(is-err r)` | 1 | `bool`, for a `Result` |
| `xs.len()` | `(len xs)` | 1 | `uint`, for a list, a buffer or a string |
| `xs.index_of(x)` | `(index-of? xs x)` | 2 | `uint?` |
| `xs.element_at(i)` | `(element-at? xs i)` | 2 | `T?` |
| `xs.concat(ys)` | `(concat xs ys)`; a chain `xs.concat(ys).concat(zs)`, `(concat xs ys zs)` | 1 | Sequence with bound `N + M` |
| `xs.append(x)` | `(append xs x)` | 1 | `List<T, N + 1>`: a **new** list |
| `xs.slice(from, to)` | `(slice? xs from to)` | 2 | The type of `xs`, optional |
| `xs.replace_at(i, x)` | `(replace-at? xs i x)` | 2 | The type of `xs`, optional |

`map`, `filter`, `fold`, `as_max_len` and brackets `xs[i]` are described in [Lists](lists.md).

A chain of `concat` is one call, `concat` being variadic in Clarity 7, whatever its operands (since v0.14; until then, only when the last one had no effect). Its operands are evaluated in the order written either way, and `concat` cannot fail once Clarity has accepted it: the bound of the result, the sum of the bounds, is checked at deployment, and each value stays within its bound. A nesting written on the right, `xs.concat(ys.concat(zs))`, stays as written.

```lucid
readonly fn label(name: Ascii<8>, id: uint): Ascii<52> {
    return "nft-".concat(name).concat(clarity::int_to_ascii(id));
}
```

```clarity
(define-read-only (label (name (string-ascii 8)) (id uint))
  (concat "nft-" name (int-to-ascii id)))
```

Since v0.9, the type of the receiver decides. A token and a map, which are names and not values, keep their own methods (`coin.balance_of(who)`, `ledger.set(k, v)`). A value of type `Trait<I>` receives the methods of its trait, whether it is a parameter, a binding `let same = token;` or the content of a `match` on a `Trait<I>?`. A contract literal, a contract imported by name (`import ledger from .ledger;`, then `ledger.credit()`, v0.12), or a constant whose value is a contract literal (`const LEDGER = .ledger;`, then `const SAME = LEDGER;`) receives the functions of that contract. Any other value receives the value methods. The receiver can be any expression: `market[id].is_none()`, `proposal.approvals.len()`, `"abc".len()`, `source().is_ok()`. The type checker then checks the type of the receiver, at its position: `` `.is_some()` applies to an optional value (T?), found uint ``.

Any other method on a value is refused by the compiler, at the position of the method:

<!-- lucid program Vault.luc
contract Vault {
    public fn pay(token: principal, to: principal): Result<bool, uint> {
        return token.transfer(1, tx.sender, to);
    }
}
-->
```text
Vault.luc:3:22: error: unknown method `transfer` on a value; value methods: is_some(), is_none(), is_ok(), is_err(), len(), index_of(item), concat(other), append(item), element_at(index), slice(from, to), replace_at(index, item), map(f, …sequences), filter(f), fold(f, initial), as_max_len(bound). A contract call is written on a Trait<I> parameter, on a `.contract` literal or on a constant that holds one
 3 |         return token.transfer(1, tx.sender, to);
   |                      ^^^^^^^^
```

There is no `push`: a Clarity list cannot be modified, and `xs.append(x)` returns a list whose bound is `N + 1`. To store it in a variable with bound `N`, bring it back to that bound with `as_max_len`: `approvals = approvals.append(tx.sender).as_max_len(20) ?? return ERR_FULL;` (see [Bounding a list](lists.md#bounding-a-list-as_max_len)).

## List literals

| Lucid form | Generated Clarity | Clarity |
|---|---|---:|
| `[a, b, c]` | `(list a b c)` | 1 |
| `[]` | `(list)` | 1 |

A trailing comma is allowed. The empty list is accepted: like `none`, it takes its type from the place where it is used (`state queue: List<uint, 5> = [];`, an argument, a field, `[].len()`). In the rare positions where Clarity cannot infer it, for example `[].index_of(1u)`, the type checker refuses it before Clarinet: `` `.index_of(item)` on a list that is always empty: the type of its elements is undetermined `` (Clarinet would report `type of expression cannot be determined`). Brackets after the name of a map read it (`ledger[k]`); after any other expression, they read an element of a sequence (`xs[i]`, since v0.10; `xs.element_at(i)` says the same thing).

## `clarity::` for any function with evaluated arguments

`clarity::name(args…)` emits `(name args…)`. The form is accepted when the registry [primitives.json](../src/primitives.json) classifies the function as `"args": "evaluated"`: each argument is an ordinary expression, evaluated once, in order, before the operation. The previous criterion was the dispatch mode of the engine (`Native`). It excluded 24 functions that stacks-core lists among its "special" functions although they evaluate all their arguments: `stx-transfer?`, `stx-transfer-memo?`, `stx-burn?`, `stx-get-balance`, `stx-account`, `list`, `concat`, `append`, `slice?`, `replace-at?`, `print`, `<`, `<=`, `>`, `>=`, `is-standard`, `principal-of?`, `principal-construct?`, `principal-destruct?`, `contract-hash?`, `secp256k1-recover?`, `secp256k1-verify`, `secp256r1-verify` and `to-ascii?`. The classification was established by reading the implementation and the typing rule of each function at the registry's commit, then checked by running each one through `clarity::` on both targets of the time.

```lucid
readonly fn digest(a: { x: uint, y: uint }, b: { y: uint, z: uint }, text: Ascii<8>): Ascii<8>? {
    let merged = clarity::merge(a, b);                       // (merge a b), two whole tuples: `y` of b wins
    return clarity::`slice?`(text, merged.x, merged.y);      // (slice? text …), or text.slice(merged.x, merged.y)
}
```

A plain name after `clarity::` is a Lucid name: the name from the Clarity documentation, each `-` written `_`, converted back: `clarity::merge`, `clarity::is_standard`, `clarity::buff_to_uint_be`, `clarity::secp256k1_verify`; a word of the language is also read as a name there (`clarity::ok`, `clarity::if`). A capital letter is refused with the spelling: `` `clarity::bitAnd`: capital letter in a name. A primitive is written as in Clarity, each `-` turned into `_`: write `clarity::bit_and` ``. Backticks give the exact name, which is required with `?`, `!`, `/` or an operator, and since v0.11 reserved for these names: `` clarity::`bit-and` `` is refused (``write `clarity::bit_and` ``). An unknown name suggests the close names: ``unknown Clarity primitive `slice`; close names: slice?``.

The 45 true special forms remain refused, with the form to use:

```text
`map` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `sequence.map(f, …sequences)` or a clarity<T> { (map …) } block)
`from-consensus-buff?` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `from_consensus_buff<T>(buffer)` or a clarity<T> { (from-consensus-buff? …) } block)
`contract-of` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `contract.of(target)` or a clarity<T> { (contract-of …) } block)
`tx-sender` requires its Clarity syntactic position (keyword: write it without parentheses)
```

They are: the forms with a name or a binding (`let`, `match`, `get`, `tuple`, `var-get`, `var-set`, `map-get?`, `map-set`, `map-insert`, `map-delete`, `contract-call?`, `contract-of`, the nine `ft-*` and `nft-*`), the lazy forms (`if`, `and`, `or`, `asserts!`), the forms with a callback function (`map`, `filter`, `fold`), with a literal type or property (`from-consensus-buff?`, `as-max-len?`, `get-burn-block-info?`, `get-stacks-block-info?`, `get-tenure-info?`, and the historical `get-block-info?`), with a context or permissions (`as-contract?`, `restrict-assets?`, the seven `with-*`, and the historical `as-contract` and `at-block`). All of them have a Lucid form; the last four that were written in a block, `from-consensus-buff?`, `get-burn-block-info?`, `get-stacks-block-info?` and `get-tenure-info?`, have one since v0.12 ([Blocks read at a height](#blocks-read-at-a-height), [Consensus encoding](#consensus-encoding)).
