# Standard library: STX, context, blocks, encoding, lists, value methods, conversions, operators, signatures and Bitcoin

Added in v0.8. The common primitives of Clarity are written in Lucid, without a `clarity` block or `clarity::`. Since v0.12, so are the blocks read at a height and the consensus encoding: no active primitive of Clarity 7 needs a `clarity` block any more. Since v0.14, the hashes, the conversions, the integer square root and logarithm and the principals are value methods ([Hashes, conversions, integers and principals](#hashes-conversions-integers-and-principals)), and so are `r.ok()` and `r.err()`, which read either side of a `Result` ([The value or the error of a Result](#the-value-or-the-error-of-a-result-rok-and-rerr)); the bitwise primitives and `pow` are operators ([Bitwise operators and powers](#bitwise-operators-and-powers)); the signatures, Bitcoin, the hash of a contract and the construction of a principal are members of roots ([Signatures, Bitcoin and principals](#signatures-bitcoin-and-principals)).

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
| `contract.hash(p)` | `(contract-hash? p)` | 4 | `Result<Buff<32>, uint>`, the hash of the code of the contract (v0.14; [Signatures, Bitcoin and principals](#signatures-bitcoin-and-principals)) |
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

`tx`, `contract`, `stx`, `block` and `chain`, and since v0.14 `secp256k1`, `secp256r1`, `ed25519` and `bitcoin` ([Signatures, Bitcoin and principals](#signatures-bitcoin-and-principals)), are reserved as roots: a declaration, a parameter, a binding or a contract imported by name with that name is refused at the position of the name (see the [collision table](naming.md#collisions-detected-before-clarinet)). Tuple fields are not affected (`entry.block`, `{ stx: 1u }`). To publish such a name, write `@name("block") state block_count: uint = 0;`, or for a parameter `@name("tx") raw_tx: Buff<1024>`, which the message gives since v0.14 (`` `tx` is a reserved root of Lucid (tx.sender, tx.sponsor), not a name. To publish `tx`, write @name("tx") before the parameter, which takes a Lucid name: for example `@name("tx") tx_value` ``); unlike `state` and `from`, a root stays reserved, since `tx.sender` would otherwise be ambiguous; `` `block` `` between backticks designates an ordinary name, distinct from the root, for example one defined in a `clarity` block. **Migration**: rename functions, variables and bindings named `stx`, `block` or `chain`.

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
Feed.luc:3:13: warning[unused-binding]: `x` is never read; to ignore the value on purpose, write `_x` or `_`
 3 |         let x = block.info(h);
   |             ^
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
        require(secp256k1.verify(payload.sha256(), signature, SIGNER), ERR_BAD_SIGNATURE);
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

- verify a signature on the bytes received (`payload.sha256()`), never on a re-encoding of the decoded value, which is not what was signed;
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
    return "nft-".concat(name).concat(id.to_ascii());
}
```

```clarity
(define-read-only (label (name (string-ascii 8)) (id uint))
  (concat "nft-" name (int-to-ascii id)))
```

Since v0.9, the type of the receiver decides. A token and a map, which are names and not values, keep their own methods (`coin.balance_of(who)`, `ledger.set(k, v)`). A value of type `Trait<I>` receives the methods of its trait, whether it is a parameter, a binding `let same = token;` or the content of a `match` on a `Trait<I>?`. A contract literal, a contract imported by name (`import ledger from .ledger;`, then `ledger.credit()`, v0.12), or a constant whose value is a contract literal (`const LEDGER = .ledger;`, then `const SAME = LEDGER;`) receives the functions of that contract. Any other value receives the value methods. The receiver can be any expression: `market[id].is_none()`, `proposal.approvals.len()`, `"abc".len()`, `source().is_ok()`. The type checker then checks the type of the receiver, at its position: `` `.is_some()` applies to an optional value (T?), found uint ``.

Any other method on a value is refused by the compiler, at the position of the method, with the methods that apply to the type of the value when the compiler knows it (since v0.14):

<!-- lucid program Vault.luc
contract Vault {
    public fn pay(token: principal, to: principal): Result<bool, uint> {
        return token.transfer(1, tx.sender, to);
    }
}
-->
```text
Vault.luc:3:22: error: unknown method `transfer` on a value of type principal; its value methods: to_ascii(), is_standard(), destruct(). A contract call is written on a Trait<I> parameter, on a `.contract` literal or on a constant that holds one
 3 |         return token.transfer(1, tx.sender, to);
   |                      ^^^^^^^^
```

There is no `push`: a Clarity list cannot be modified, and `xs.append(x)` returns a list whose bound is `N + 1`. To store it in a variable with bound `N`, bring it back to that bound with `as_max_len`: `approvals = approvals.append(tx.sender).as_max_len(20) ?? return ERR_FULL;` (see [Bounding a list](lists.md#bounding-a-list-as_max_len)).

## Hashes, conversions, integers and principals

Added in v0.14. Each primitive below is a method of the value it reads, which Clarity takes as its first argument: `x.m()` is `(f x)`, one call, as the table writes it. Before v0.14 they were written `clarity::sha256(x)`, `` clarity::`string-to-uint?`(s) ``, which stays accepted.

```lucid
contract Ids {
    const ERR_NOT_A_NUMBER = err(100);

    // The URI of a token: its id as decimal digits.
    readonly fn token_uri(id: uint): Ascii<64> {
        return "ipfs://meta/".concat(id.to_ascii()).concat(".json");
    }

    // An id typed by a user, as text.
    readonly fn parse_id(text: Ascii<20>): Result<uint, uint> {
        return ok(text.parse_uint() ?? return ERR_NOT_A_NUMBER);
    }

    // A commitment: the hash of a 4-byte big-endian id and a salt.
    readonly fn commitment(id: Buff<4>, salt: Buff<32>): Buff<32> {
        return id.concat(salt).sha256();
    }
    readonly fn id_of(id: Buff<4>): uint {
        return id.to_uint_be();
    }

    // Quadratic voting: the weight of a stake is its square root.
    readonly fn weight(stake: uint): uint {
        return stake.sqrt();
    }

    // Only principals of this network can spend: a mainnet address on a testnet cannot.
    readonly fn can_spend(who: principal): bool {
        return who.is_standard();
    }
}
```

```clarity
(define-read-only (token-uri (id uint))
  (concat "ipfs://meta/" (int-to-ascii id) ".json"))

(define-read-only (parse-id (text (string-ascii 20)))
  (ok (unwrap! (string-to-uint? text) ERR_NOT_A_NUMBER)))

(define-read-only (commitment (id (buff 4)) (salt (buff 32)))
  (sha256 (concat id salt)))

(define-read-only (id-of (id (buff 4)))
  (buff-to-uint-be id))

(define-read-only (weight (stake uint))
  (sqrti stake))

(define-read-only (can-spend (who principal))
  (is-standard who))
```

| Lucid form | Generated Clarity | Clarity | Receiver → result |
|---|---|---:|---|
| `x.sha256()`, `x.keccak256()`, `x.sha512_256()` | `(sha256 x)`, `(keccak256 x)`, `(sha512/256 x)` | 1 | a buffer, an int or a uint → `Buff<32>` |
| `x.hash160()` | `(hash160 x)`: RIPEMD-160 of SHA-256 | 1 | → `Buff<20>` |
| `x.sha512()` | `(sha512 x)` | 1 | → `Buff<64>` |
| `b.to_uint_le()`, `b.to_uint_be()` | `(buff-to-uint-le b)`, `(buff-to-uint-be b)` | 2 | a buffer of at most 16 bytes → `uint` |
| `b.to_int_le()`, `b.to_int_be()` | `(buff-to-int-le b)`, `(buff-to-int-be b)` | 2 | a buffer of at most 16 bytes → `int`, two's complement |
| `u.to_int()` | `(to-int u)` | 1 | `uint` → `int`; **aborts** at 2^127 or more |
| `i.to_uint()` | `(to-uint i)` | 1 | `int` → `uint`; **aborts** below 0 |
| `n.to_ascii()` | `(int-to-ascii n)` | 2 | an int or a uint → `Ascii<40>`, its decimal digits (`5u` gives `"5"`) |
| `x.to_ascii()` | `(to-ascii? x)` | 4 | a bool, a principal, a buffer or a Utf8 string → `Result<Ascii<N>, uint>`; `err(1u)` for a Utf8 string that is not ASCII |
| `n.to_utf8()` | `(int-to-utf8 n)` | 2 | an int or a uint → `Utf8<40>` |
| `s.parse_int()`, `s.parse_uint()` | `(string-to-int? s)`, `(string-to-uint? s)` | 2 | an Ascii or Utf8 string → `int?`, `uint?`: `none` when it is not a number |
| `n.sqrt()` | `(sqrti n)` | 1 | an int or a uint → the same type, the floor of the square root; **aborts** on a negative |
| `n.log2()` | `(log2 n)` | 1 | an int or a uint → the same type, the floor; **aborts** below 1 |
| `p.is_standard()` | `(is-standard p)` | 2 | `principal` → `bool` |
| `p.destruct()` | `(principal-destruct? p)` | 2 | `principal` → `Result<{ hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }, …>` |

**One name, or two.** A method has one name when the operation means the same thing whatever the receiver, and two when it does not. `x.to_ascii()` is the text of the value: on a number it is `int-to-ascii`, its digits, which cannot fail; on any other value it is `to-ascii?`, a `Result`, since a Utf8 string may not be ASCII. The result type therefore follows the receiver: `Ascii<40>` for a number, `Result<Ascii<N>, uint>` otherwise. Lucid never writes `to-ascii?` on a number, which gives the Clarity literal, `"u5"` for `5u`, a mistake found on mainnet (`(unwrap! (to-ascii? proposal-id) (err u200))` gives `"u3"`). When the compiler does not know the type of the receiver (a function of a Clarity dependency or of a `clarity` block), `to_ascii` is refused, with the two qualified forms. `to_int` and `parse_int` are two names: the first converts a uint and aborts out of range, the second reads a string and gives `none`.

What to know:

- **Hashing an integer hashes its 16 bytes, little-endian.** `1.sha256()` and `1u.sha256()` are the same digest, the SHA-256 of `0x01000000000000000000000000000000`. It is not Solidity's `abi.encodePacked`, which encodes a uint256 on 32 bytes, big-endian. A principal is hashed through its encoding: `to_consensus_buff(p)!.sha256()`.
- **`to_ascii` on a buffer writes its hex.** `0x68656c6c6f.to_ascii()` is `ok("0x68656c6c6f")`, not `"hello"`. A principal gives its address (`"ST1PQ…"`, with `.name` for a contract), a bool `"true"` or `"false"`.
- **`is_standard` tests the network, not the kind of principal.** It is true when the principal can spend on this network (SP or SM on mainnet, ST or SN on a testnet), a contract principal included. `p.destruct()` gives its parts in `ok(…)` on this network, and the same tuple in `err(…)` on another; since Stacks 4.1 it aborts on a contract name longer than 40 characters.
- **The aborts are runtime errors.** `to_int`, `to_uint`, `sqrt` and `log2` stop the transaction outside their domain, as arithmetic does. Check the value first when the input comes from a user.
- On a `Trait<I>`, a contract literal or a constant that holds one, a method is a call of that contract: write `contract.of(t).is_standard()`, or bind the principal first.

The receiver must have the type the primitive takes, and the compiler says what to write otherwise:

<!-- lucid program Vault.luc
contract Vault {
    readonly fn amount(text: Ascii<12>): uint {
        return text.to_uint();
    }
}
-->
```text
Vault.luc:3:16: error: `.to_uint()` applies to an int, found Ascii<12>; to read a number from a string: `text.parse_uint()`
 3 |         return text.to_uint();
   |                ^^^^
```

## The value or the error of a Result: `r.ok()` and `r.err()`

Added in v0.14. `r.ok()` is the value of a `Result` as an optional, `some` for `ok(…)` and `none` for `err(…)`; `r.err()` is its error. With `!`, `??` and `?? return`, they read the error side of a `Result`, which `r!`, `r?` and `r ?? return e` do not:

```lucid
contract Escrow {
    const ERR_PAID = err(200);

    private fn settle(id: uint): Result<uint, uint> {
        if id == 0 {
            return err(404);
        }
        return ok(id * 10);
    }

    // The error code of a settlement, if it failed.
    readonly fn failure(id: uint): uint? {
        return settle(id).err();
    }

    // The amount settled, or 0.
    readonly fn amount(id: uint): uint {
        return settle(id).ok() ?? 0;
    }

    // Refund only what failed: the error code, or leave with ERR_PAID.
    readonly fn refund_code(id: uint): Result<uint, uint> {
        let code = settle(id).err() ?? return ERR_PAID;
        return ok(code);
    }
}
```

```clarity
(define-read-only (failure (id uint))
  (match (settle id) lucid-unused-0 none lucid-err-1 (some lucid-err-1)))

(define-read-only (amount (id uint))
  (match (settle id) lucid-ok-2 lucid-ok-2 lucid-unused-3 u0))

(define-read-only (refund-code (id uint))
  (let ((code (unwrap-err! (settle id) ERR_PAID)))
    (ok code)))
```

| Lucid form | Generated Clarity | What the type of `r` needs |
|---|---|---|
| `r.err()!` | `(unwrap-err-panic r)`: the error, the transaction aborted on `ok(…)` | its error type |
| `r.err() ?? return e` | `(unwrap-err! r e)`; for an exit value with an effect, `(let ((v r)) (asserts! (is-err v) e) (unwrap-err-panic v))`, as `x ?? return e` | its error type |
| `r.ok() ?? d`, `r.err() ?? d` | `(match r v v w d)`, `(match r w d e e)`: `d` evaluated only for the other side | both types |
| `r.ok()`, `r.err()` elsewhere | `(match r v (some v) w none)`, `(match r w none e (some e))` | both types |

`r.ok()!` and `r.ok() ?? return e` are refused with what they mean, `r!` and `r ?? return e`, which read the value of a `Result` already. A `match` on a response is typed by Clarity only when both its types are known: a private function that only returns `ok(…)` has an undetermined error type, whatever its annotation, and `.ok()` on it is refused with the form to write (`` `.ok()` on a value of type Result<uint, _>: it is always `ok(…)`, the type of its error is undetermined and Clarity cannot type the `match` that `.ok()` is written with; extract the value with `!` ``). `unwrap-err-panic` and `unwrap-err!` need only the error type: `r.err()!` and `r.err() ?? return e` work on a function that only returns `err(…)`. `ok` and `err` are words of Lucid: after a dot they are these methods only, and a field named `ok` is written `` t.`ok` ``.

## Bitwise operators and powers

Added in v0.14. The bitwise primitives of Clarity and `pow` are operators, as in Rust, Solidity and TypeScript, on an `int` or a `uint`:

```lucid
contract Roles {
    const ADMIN = 1 << 0;
    const MINTER = 1 << 1;
    const DECIMALS = 6;

    map roles: Map<principal, uint>;

    public fn grant(who: principal, role: uint): Result<uint, uint> {
        let granted = (roles[who] ?? 0) | role;
        roles[who] = granted;
        return ok(granted);
    }

    readonly fn can_mint(who: principal): bool {
        return (roles[who] ?? 0) & (ADMIN | MINTER) != 0;
    }

    // An amount in whole tokens, in base units.
    readonly fn base_units(tokens: uint): uint {
        return tokens * 10 ** DECIMALS;
    }
}
```

```clarity
(define-constant ADMIN (bit-shift-left u1 u0))

(define-constant MINTER (bit-shift-left u1 u1))

(define-constant DECIMALS u6)

(define-map roles principal uint)

(define-public (grant (who principal) (role uint))
  (let ((granted (bit-or (default-to u0 (map-get? roles who)) role)))
    (map-set roles who granted)
    (ok granted)))

(define-read-only (can-mint (who principal))
  (not (is-eq (bit-and (default-to u0 (map-get? roles who)) (bit-or ADMIN MINTER)) u0)))

(define-read-only (base-units (tokens uint))
  (* tokens (pow u10 DECIMALS)))
```

| Lucid form | Generated Clarity | Clarity | Rule |
|---|---|---:|---|
| `a & b`, `a \| b` | `(bit-and a b)`, `(bit-or a b)`; a chain `a & b & c` is one call, `(bit-and a b c)` | 2 | `a` and `b` of the same type, `int` or `uint`; never fails |
| `a ^ b` | `(xor a b)`; a chain `a ^ b ^ c` is `(bit-xor a b c)` | 1, 2 | the same; `xor` is 4 bytes shorter than `bit-xor`, at the same cost |
| `~a` | `(bit-not a)` | 2 | the bits of `a` inverted: `~0u` is 2^128 - 1, `~5` is -6 |
| `a << n`, `a >> n` | `(bit-shift-left a n)`, `(bit-shift-right a n)` | 2 | `n` is a `uint`, whatever the type of `a`; on an `int`, `>>` keeps the sign (`-8 >> 1` is -4) |
| `a ** b` | `(pow a b)`; `a ** b ** c` is `(pow a (pow b c))` | 1 | `a` and `b` of the same type; aborts on overflow, and on a negative exponent or one above 2^32 - 1, unless `a` is 0 or 1 (`0 ** 0` is 1) |
| `x &= e;`, `x \|= e;`, `x ^= e;`, `x <<= n;`, `x >>= n;` | `(var-set x (bit-and (var-get x) e))`… | 2 | `x = x op e`, on a numeric `state` ([Compound assignments](storage.md#compound-assignments)) |

**Precedence**, from the tightest: the unary operators `!`, `-` and `~`, then `**`, `* / %`, `+ -`, `<< >>`, `&`, `^`, `|`, the comparisons, `&&`, `||` and `??`, as in Rust, with the `**` of Solidity and JavaScript. So `a & MASK == 0` is `(a & MASK) == 0`, `1 << n + 1` is `1 << (n + 1)` and `a | b ^ c & d` is `a | (b ^ (c & d))`. `-x ** 2` is refused, as JavaScript refuses it: Python reads `-(x ** 2)`, Solidity `(-x) ** 2`; write the one you mean:

<!-- lucid program Vault.luc
contract Vault {
    readonly fn square(x: int): int {
        return -x ** 2;
    }
}
-->
```text
Vault.luc:3:16: error: `-x ** 2` is ambiguous: write `(-x) ** 2` or `-(x ** 2)`
 3 |         return -x ** 2;
   |                ^
```

What to know:

- **A shift wraps.** Clarity takes the amount modulo 128 (`x << 129` is `x << 1`) and drops the bits that leave on the left, without the abort of `*` (`3u << 127` is 2^127, as in Solidity). A literal amount of 128 or more is refused (`` shift by 130: Clarity takes the amount modulo 128, so `x << 130` is `x << 2`; write an amount below 128 ``).
- **`**` aborts**, as `*` does. A negative literal exponent is refused, and so is a power of two literals that overflows: `const MAX = 2 ** 127;` is an `int`, which cannot hold it, and would make the deployment abort; `const MAX: uint = 2 ** 127;` is a `uint`. An `int` raised to a `uint` is refused with the conversion (`` convert with `n.to_int()` ``).
- **`^` is an exclusive or**, as in Rust, Solidity and JavaScript, never a power: the warning `xor-power` reports `10 ^ 6`, which is 12, and `2 ^ n` ([Warnings](warnings.md)).
- **On booleans**, the logical operators: `&` on two bools is refused with `&&`, `|` with `||`, `^` with `!=`; `!x` on an integer gives `~x`, its bitwise not.
- **Inert.** The bitwise operators cannot fail: with inert operands, they are inert, so `o ?? (flags | 1)` gives `default-to`, and a chain of `&`, `|` or `^` is one call whatever its operands, evaluated in the order written. `**`, which can abort, is not.
- `map`, `filter` and `fold` take a native function by its name: `xs.fold(clarity::bit_or, 0)`, `xs.fold(clarity::pow, 1)` ([Lists](lists.md)).

## Signatures, Bitcoin and principals

Added in v0.14. The primitives that check a signature, read a Bitcoin transaction, hash the code of a contract or build a principal are members of a root, their arguments in the order Clarity takes them:

```lucid
contract Claims {
    const ERR_SIGNATURE = err(100);
    const ERR_OUTPUT = err(101);
    const ERR_CODE = err(102);

    map claimed: Map<principal, uint>;

    // A claim signed by a key: the principal of that key receives it.
    public fn claim(amount: uint, signature: Buff<65>, key: Buff<33>): Result<principal, uint> {
        let signed = to_consensus_buff({ amount: amount, contract: contract.self })
            ?? return ERR_SIGNATURE;
        let digest = signed.sha256();
        require(secp256k1.verify(digest, signature, key), ERR_SIGNATURE);
        let owner = principal.of(key) ?? return ERR_SIGNATURE;
        claimed[owner] = amount;
        return ok(owner);
    }

    readonly fn claimed_by(who: principal): uint {
        return claimed[who] ?? 0;
    }

    // The amount of the first output of a Bitcoin transaction, and its txid.
    readonly fn first_output(tx_bytes: Buff<4096>): Result<{ amount: uint, txid: Buff<32> }, uint> {
        let output = bitcoin.tx_output(tx_bytes, 0) ?? return ERR_OUTPUT;
        return ok({ amount: output.amount, txid: output.txid });
    }

    // Whether a contract runs the code that was reviewed.
    readonly fn reviewed(target: principal, expected: Buff<32>): Result<bool, uint> {
        let code = contract.hash(target) ?? return ERR_CODE;
        return ok(code == expected);
    }
}
```

```clarity
(define-public (claim (amount uint) (signature (buff 65)) (key (buff 33)))
  (let ((signed (unwrap! (to-consensus-buff? { amount: amount, contract: current-contract }) ERR_SIGNATURE))
        (digest (sha256 signed)))
    (asserts! (secp256k1-verify digest signature key) ERR_SIGNATURE)
    (let ((owner (unwrap! (principal-of? key) ERR_SIGNATURE)))
      (map-set claimed owner amount)
      (ok owner))))

(define-read-only (claimed-by (who principal))
  (default-to u0 (map-get? claimed who)))

(define-read-only (first-output (tx-bytes (buff 4096)))
  (let ((output (unwrap! (get-bitcoin-tx-output? tx-bytes u0) ERR_OUTPUT)))
    (ok { amount: (get amount output), txid: (get txid output) })))

(define-read-only (reviewed (target principal) (expected (buff 32)))
  (let ((code (unwrap! (contract-hash? target) ERR_CODE)))
    (ok (is-eq code expected))))
```

| Lucid form | Generated Clarity | Clarity | Result |
|---|---|---:|---|
| `secp256k1.verify(hash, signature, key)` | `(secp256k1-verify hash signature key)` | 1 | `bool`; `hash` a `Buff<32>`, `signature` 64 or 65 bytes (r, s and the recovery id), `key` a compressed key of 33 bytes |
| `secp256k1.recover(hash, signature)` | `(secp256k1-recover? hash signature)` | 1 | `Result<Buff<33>, uint>`: the key that signed; `err(1)` when no key can be recovered, `err(2)` for a malformed signature (a recovery id above 3) |
| `secp256k1.decompress(key)` | `(secp256k1-decompress? key)` | 6 | `Result<Buff<65>, uint>`, the uncompressed key; `err(1)` for an invalid key |
| `secp256r1.verify(hash, signature, key)` | `(secp256r1-verify hash signature key)` | 4 | `bool`; the NIST P-256 curve of passkeys, `signature` the 64 bytes of r and s, over `hash`, which is the digest itself |
| `ed25519.verify(message, signature, key)` | `(ed25519-verify message signature key)` | 6 | `bool`; `message` up to 1 MiB, `signature` 64 bytes, `key` 32 bytes |
| `bitcoin.tx_output(tx_bytes, vout)` | `(get-bitcoin-tx-output? tx_bytes vout)` | 6 | `Result<{ amount: uint, script: Buff<1024>, txid: Buff<32> }, uint>`: the output `vout` of a serialized transaction and its txid, in internal byte order; `err(1)` not a transaction, `err(2)` no such output, `err(3)` a script over 1,024 bytes |
| `bitcoin.verify_merkle_proof(leaf, root, index, count, siblings)` | `(verify-merkle-proof leaf root index count siblings)` | 6 | `bool`: whether `leaf` is the transaction `index` of the `count` of a block whose merkle root is `root`; `siblings` a `List<Buff<32>, 24>` |
| `contract.hash(p)` | `(contract-hash? p)` | 4 | `Result<Buff<32>, uint>`, the SHA-512/256 of the code of the contract; `err(1)` for a standard principal, `err(2)` for a contract that does not exist |
| `principal.construct(version, bytes)`, `principal.construct(version, bytes, name)` | `(principal-construct? version bytes)`, `(principal-construct? version bytes name)` | 2 | `Result<principal, E>`, a standard or a contract principal; the error `E` is a tuple of an `error_code` (`0`: a version of another network, the principal in its `value`; `1`: a bad version or hash; `2`: a bad name) and a `value: principal?` |
| `principal.of(key)` | `(principal-of? key)` | 1 | `Result<principal, uint>`, the principal of a public key on the network; `err(1)` for an invalid key |

What to know:

- **`secp256r1.verify` takes the digest**, as `secp256k1.verify` does: a P-256 signature made over a message by WebAuthn or a hardware key is checked against `message.sha256()`. `ed25519.verify` takes the message itself.
- **Byte order.** The `txid` of `bitcoin.tx_output` is in internal order, the raw double SHA-256, ready for `bitcoin.verify_merkle_proof`; block explorers show it reversed.
- **`principal.construct` has a field that Lucid cannot spell**: Clarity names it `error_code`, with an underscore, which Lucid writes between backticks in a type (`{ `` `error_code` ``: uint, value: principal? }`) and in a read (`` e.`error_code` ``).
- **`principal.of` and `contract.of` are parallel in spelling only**: the first returns a `Result` and depends on the network, the second a plain principal.
- **The roots are reserved.** `secp256k1`, `secp256r1`, `ed25519` and `bitcoin` cannot name a declaration, a parameter or a binding (`@name("bitcoin")` publishes such a name), and `principal` stays a type everywhere but before `.construct` and `.of`. A tuple field may bear these names.

## List literals

| Lucid form | Generated Clarity | Clarity |
|---|---|---:|
| `[a, b, c]` | `(list a b c)` | 1 |
| `[]` | `(list)` | 1 |

A trailing comma is allowed. The empty list is accepted: like `none`, it takes its type from the place where it is used (`state queue: List<uint, 5> = [];`, an argument, a field, `[].len()`). In the rare positions where Clarity cannot infer it, for example `[].index_of(1u)`, the type checker refuses it before Clarinet: `` `.index_of(item)` on a list that is always empty: the type of its elements is undetermined `` (Clarinet would report `type of expression cannot be determined`). Brackets after the name of a map read it (`ledger[k]`); after any other expression, they read an element of a sequence (`xs[i]`, since v0.10; `xs.element_at(i)` says the same thing).

## `clarity::` for any function with evaluated arguments

`clarity::name(args…)` emits `(name args…)`. Since v0.14, most of the primitives it served have a Lucid form ([Hashes, conversions, integers and principals](#hashes-conversions-integers-and-principals)); it stays accepted, and it names a native function for `map`, `filter` and `fold` ([Lists](lists.md)), which a method cannot. The form is accepted when the registry [primitives.json](../src/primitives.json) classifies the function as `"args": "evaluated"`: each argument is an ordinary expression, evaluated once, in order, before the operation. The previous criterion was the dispatch mode of the engine (`Native`). It excluded 24 functions that stacks-core lists among its "special" functions although they evaluate all their arguments: `stx-transfer?`, `stx-transfer-memo?`, `stx-burn?`, `stx-get-balance`, `stx-account`, `list`, `concat`, `append`, `slice?`, `replace-at?`, `print`, `<`, `<=`, `>`, `>=`, `is-standard`, `principal-of?`, `principal-construct?`, `principal-destruct?`, `contract-hash?`, `secp256k1-recover?`, `secp256k1-verify`, `secp256r1-verify` and `to-ascii?`. The classification was established by reading the implementation and the typing rule of each function at the registry's commit, then checked by running each one through `clarity::` on both targets of the time.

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
