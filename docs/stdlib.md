# Standard library

Every primitive of Clarity has a Lucid form: a member of a root such as `stx` or `block`, a method of a value, or an operator. This page gives each family, with the Clarity it becomes.

## STX and the context of a call

The roots `stx`, `contract`, `block`, `chain` and `tx` give the STX operations and what a call knows of its context: who calls, the contract itself, the height and the time.

```lucid
contract Tips {
    const ERR_ALREADY_TIPPED = err(100);

    map tips: Map<principal, { amount: uint, height: uint }>;

    public fn tip(amount: uint): Result<uint, uint> {
        require(tips[tx.sender].is_none(), ERR_ALREADY_TIPPED);
        stx.transfer(amount, tx.sender, contract.self)?;
        tips[tx.sender] = { amount: amount, height: block.height };
        return ok(stx.balance_of(contract.self));
    }

    readonly fn context(): { caller: principal, height: uint, mainnet: bool } {
        return { caller: contract.caller, height: block.height, mainnet: chain.is_mainnet };
    }
}
```

```clarity
(define-public (tip (amount uint))
  (begin
    (asserts! (is-none (map-get? tips tx-sender)) ERR_ALREADY_TIPPED)
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set tips tx-sender { amount: amount, height: stacks-block-height })
    (ok (stx-get-balance current-contract))))

(define-read-only (context)
  { caller: contract-caller, height: stacks-block-height, mainnet: is-in-mainnet })
```

| Lucid | Clarity | Result |
|---|---|---|
| `stx.transfer(amount, sender, recipient)` | `(stx-transfer? amount sender recipient)` | `Result<bool, uint>` |
| `stx.transfer_memo(amount, sender, recipient, memo)` | `(stx-transfer-memo? amount sender recipient memo)` | `Result<bool, uint>`; `memo` is a `Buff<34>` |
| `stx.burn(amount, sender)` | `(stx-burn? amount sender)` | `Result<bool, uint>` |
| `stx.balance_of(who)` | `(stx-get-balance who)` | `uint` |
| `stx.account(who)` | `(stx-account who)` | `{ locked: uint, unlock_height: uint, unlocked: uint }` |
| `stx.liquid_supply` | `stx-liquid-supply` | `uint` |
| `contract.self` | `current-contract` | `principal` |
| `contract.caller` | `contract-caller` | `principal` |
| `contract.of(t)` | `(contract-of t)` | `principal`, for a `Trait<I>` parameter |
| `contract.hash(p)` | `(contract-hash? p)` | `Result<Buff<32>, uint>` ([Signatures, Bitcoin and principals](#signatures-bitcoin-and-principals)) |
| `block.height` | `stacks-block-height` | `uint` |
| `block.time` | `stacks-block-time` | `uint`, in seconds |
| `block.burn_height` | `burn-block-height` | `uint` |
| `block.tenure_height` | `tenure-height` | `uint` |
| `chain.id` | `chain-id` | `uint` |
| `chain.is_mainnet` | `is-in-mainnet` | `bool` |
| `chain.is_regtest` | `is-in-regtest` | `bool` |
| `tx.sender` | `tx-sender` | `principal` |
| `tx.sponsor` | `tx-sponsor?` | `principal?` |

`tx.sender` is the signer of the transaction, and `stx.transfer` moves STX only from it. `contract.caller` is the principal that called this function, which may be a contract between them: to check who may call, compare `contract.caller` ([`contract.caller` is `msg.sender`](guide-solidity.md#contractcaller-is-msgsender-txsender-is-txorigin)).

The names of the roots are reserved: a declaration, a parameter or a binding named `block` is refused, and `@name("block")` publishes that name ([Collisions](naming.md#collisions)).

## Blocks read at a height

`block.info(h)`, `block.tenure_info(h)` and `block.burn_info(h)` read a past block, one property at a time. Each read is an optional: `none` when the block cannot be read.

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
        require(contract.caller == OWNER, ERR_NOT_OWNER);
        price = p;
        written_at = block.height;
        return ok(true);
    }

    // The price, if the block that wrote it is less than an hour old.
    readonly fn fresh_price(): Result<uint, uint> {
        let at = block.info(written_at).time ?? return ERR_NO_BLOCK;
        require(block.time - at <= MAX_AGE, ERR_STALE);
        return ok(price);
    }
}
```

```clarity
(define-read-only (fresh-price)
  (let ((at (unwrap! (get-stacks-block-info? time (var-get written-at)) ERR_NO_BLOCK)))
    (asserts! (<= (- stacks-block-time at) MAX_AGE) ERR_STALE)
    (ok (var-get price))))
```

| Lucid | Clarity | Result |
|---|---|---|
| `block.info(h).id_header_hash` | `(get-stacks-block-info? id-header-hash h)` | `Buff<32>?`, unique across forks |
| `block.info(h).header_hash` | `(get-stacks-block-info? header-hash h)` | `Buff<32>?` |
| `block.info(h).time` | `(get-stacks-block-info? time h)` | `uint?`, the time of the Stacks block |
| `block.tenure_info(h).time` | `(get-tenure-info? time h)` | `uint?`, the time of the Bitcoin block that started the tenure |
| `block.tenure_info(h).vrf_seed` | `(get-tenure-info? vrf-seed h)` | `Buff<32>?` |
| `block.tenure_info(h).burnchain_header_hash` | `(get-tenure-info? burnchain-header-hash h)` | `Buff<32>?` |
| `block.tenure_info(h).miner_address` | `(get-tenure-info? miner-address h)` | `principal?` |
| `block.tenure_info(h).miner_spend_winner` | `(get-tenure-info? miner-spend-winner h)` | `uint?`, in satoshis |
| `block.tenure_info(h).miner_spend_total` | `(get-tenure-info? miner-spend-total h)` | `uint?`, in satoshis |
| `block.tenure_info(h).block_reward` | `(get-tenure-info? block-reward h)` | `uint?` |
| `block.burn_info(h).header_hash` | `(get-burn-block-info? header-hash h)` | `Buff<32>?` |
| `block.burn_info(h).pox_addrs` | `(get-burn-block-info? pox-addrs h)` | `{ addrs: List<{ hashbytes: Buff<32>, version: Buff<1> }, 2>, payout: uint }?` |
| `block.burn_info(h).pox_addrs.payout` | `(get payout (get-burn-block-info? pox-addrs h))` | `uint?`, a field read through the optional |

**The current block is never readable.** `block.info(h)` and `block.tenure_info(h)` give `none` for `block.height` and above: in the transaction of `set_price`, `fresh_price` gives `ERR_NO_BLOCK`, and one block later it reads the time. The time of the current block is `block.time`, and the last readable block is `block.height - 1`. `block.burn_info` reads Bitcoin blocks up to the current one, `block.burn_height` included. The warning [`unreadable-height`](warnings.md#unreadable-height) reports the heights that are never readable.

**Three kinds of height.** `block.height` counts Stacks blocks, `block.tenure_height` tenures and `block.burn_height` Bitcoin blocks. `block.info` and `block.tenure_info` take a Stacks block height: `block.tenure_info(h)` is the tenure of block `h`, not tenure number `h`. `block.burn_info` takes a Bitcoin block height. In simnet the three advance together, so a test does not catch a height of the wrong kind; the warning [`height-domain`](warnings.md#height-domain) reports the clear cases.

**Two clocks.** `block.info(h).time` is the time that the miner set on the Stacks block. `block.tenure_info(h).time` is the time of the Bitcoin block that started its tenure, accurate to about two hours, and can be earlier than that of the tenure before.

Each property read is one call, which Clarity charges, so `block.info(h)` alone is not a value. `block_reward` is `none` until the reward matures, at least 101 blocks later on mainnet. In the simnet of Clarinet 4.3.0, reading `miner_spend_winner` stops the call with an internal error. A function named like a property that it reads, `time`, is refused as recursive, since Clarity reads the property as the name of the function ([Recursion](contracts.md#recursion)): name it `block_time`.

## Consensus encoding

`from_consensus_buff<T>(b)` decodes the bytes `b` into a value of type `T`, and `to_consensus_buff(x)` encodes `x`: the serialization of Clarity, SIP-005. `T` is the schema that Clarity checks as it reads the bytes, and a struct gives its tuple.

```lucid
contract Orders {
    const ERR_BAD_PAYLOAD = err(300);
    const ERR_BAD_SIGNATURE = err(301);
    const ERR_REPLAY = err(302);

    struct Order { user: principal, amount: uint, nonce: uint }

    map filled: Map<uint, bool>;

    // An order signed by its user, over the bytes received.
    public fn fill(payload: Buff<200>, signature: Buff<65>): Result<uint, uint> {
        let order = from_consensus_buff<Order>(payload) ?? return ERR_BAD_PAYLOAD;
        let key = secp256k1.recover(payload.sha256(), signature) ?? return ERR_BAD_SIGNATURE;
        let signer = principal.of(key) ?? return ERR_BAD_SIGNATURE;
        require(signer == order.user, ERR_BAD_SIGNATURE);
        require(filled[order.nonce].is_none(), ERR_REPLAY);
        filled[order.nonce] = true;
        return ok(order.amount);
    }

    readonly fn encode(order: Order): Buff<208>? {
        return to_consensus_buff(order);
    }
}
```

```clarity
(define-public (fill (payload (buff 200)) (signature (buff 65)))
  (let ((order (unwrap! (from-consensus-buff? { user: principal, amount: uint, nonce: uint } payload) ERR_BAD_PAYLOAD))
        (key (unwrap! (secp256k1-recover? (sha256 payload) signature) ERR_BAD_SIGNATURE))
        (signer (unwrap! (principal-of? key) ERR_BAD_SIGNATURE)))
    (asserts! (is-eq signer (get user order)) ERR_BAD_SIGNATURE)
    (asserts! (is-none (map-get? filled (get nonce order))) ERR_REPLAY)
    (map-set filled (get nonce order) true)
    (ok (get amount order))))

(define-read-only (encode (order { user: principal, amount: uint, nonce: uint }))
  (to-consensus-buff? order))
```

**Decoding drops the fields that `T` does not have.** Extra bytes, a missing field or a bound exceeded give `none`, but bytes that encode `{ user, amount, nonce, memo }` decode into an `Order`, without `memo`. Two different buffers can therefore give the same order:

- verify a signature on the bytes received, as `fill` does, never on a re-encoding of the decoded value;
- key a replay guard on what identifies the value, its nonce here, not on the hash of the bytes, which a second buffer with an extra field would pass.

`T` may not hold a `Trait<I>`: Clarity accepts the type, but decodes no value that holds a contract. Decode a `principal` instead.

`to_consensus_buff(x)` is a `Buff<N>?`, `N` being the largest encoding of a value of the type of `x`. The type checker computes it, and says it when the declared type is too small:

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

## Methods of values

An optional, a response, a list, a buffer or a string has methods, each one Clarity call with the value as its first argument.

```lucid
readonly fn label(name: Ascii<8>, id: uint): Ascii<52> {
    return "nft-".concat(name).concat(id.to_ascii());
}
```

```clarity
(define-read-only (label (name (string-ascii 8)) (id uint))
  (concat "nft-" name (int-to-ascii id)))
```

| Lucid | Clarity | Result |
|---|---|---|
| `x.is_some()`, `x.is_none()` | `(is-some x)`, `(is-none x)` | `bool`, for an optional |
| `r.is_ok()`, `r.is_err()` | `(is-ok r)`, `(is-err r)` | `bool`, for a `Result` |
| `xs.len()` | `(len xs)` | `uint`, for a list, a buffer or a string |
| `xs.index_of(x)` | `(index-of? xs x)` | `uint?` |
| `xs.element_at(i)` | `(element-at? xs i)` | `T?`, as `xs[i]` |
| `xs.concat(ys)` | `(concat xs ys)` | the bound is the sum of the two |
| `xs.append(x)` | `(append xs x)` | `List<T, N + 1>` |
| `xs.slice(from, to)` | `(slice? xs from to)` | the type of `xs`, optional |
| `xs.replace_at(i, x)` | `(replace-at? xs i x)` | the type of `xs`, optional |

A chain of `concat` is one call, as `label` shows. A list is never changed in place: `xs.append(x)` returns a new list, one longer, and `as_max_len` brings it back to the bound of a variable ([Bounding a list](lists.md#bounding-a-list-as_max_len)). `map`, `filter` and `fold` are on [Lists](lists.md).

The type of the receiver decides what a method is. A map and a token have their own methods ([Storage](storage.md)), and a `Trait<I>` or a contract has the functions of that contract. Any other method is refused, with the methods of the type:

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

`[a, b, c]` is `(list a b c)`. `[]` is the empty list, which takes its type from where it stands, as `none` does: `state queue: List<uint, 5> = [];`.

## Hashes, conversions, integers and principals

A hash, a conversion, a square root or a logarithm, or a test of a principal is a method of the value it reads: `x.sha256()` is `(sha256 x)`.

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

(define-read-only (weight (stake uint))
  (sqrti stake))
```

| Lucid | Clarity | Receiver → result |
|---|---|---|
| `x.sha256()`, `x.keccak256()`, `x.sha512_256()` | `(sha256 x)`, `(keccak256 x)`, `(sha512/256 x)` | a buffer, an int or a uint → `Buff<32>` |
| `x.hash160()` | `(hash160 x)`, RIPEMD-160 of SHA-256 | → `Buff<20>` |
| `x.sha512()` | `(sha512 x)` | → `Buff<64>` |
| `b.to_uint_le()`, `b.to_uint_be()` | `(buff-to-uint-le b)`, `(buff-to-uint-be b)` | a buffer of at most 16 bytes → `uint` |
| `b.to_int_le()`, `b.to_int_be()` | `(buff-to-int-le b)`, `(buff-to-int-be b)` | a buffer of at most 16 bytes → `int` |
| `u.to_int()` | `(to-int u)` | `uint` → `int`; aborts at 2^127 or more |
| `i.to_uint()` | `(to-uint i)` | `int` → `uint`; aborts below 0 |
| `n.to_ascii()` | `(int-to-ascii n)` | an integer → `Ascii<40>`, its digits: `5u` gives `"5"` |
| `x.to_ascii()` | `(to-ascii? x)` | a bool, a principal, a buffer or a Utf8 string → `Result<Ascii<N>, uint>` |
| `n.to_utf8()` | `(int-to-utf8 n)` | an integer → `Utf8<40>` |
| `s.parse_int()`, `s.parse_uint()` | `(string-to-int? s)`, `(string-to-uint? s)` | a string → `int?`, `uint?` |
| `n.sqrt()`, `n.log2()` | `(sqrti n)`, `(log2 n)` | an integer → the same type, rounded down; aborts on a negative, and `log2` on 0 |
| `p.is_standard()` | `(is-standard p)` | `principal` → `bool` |
| `p.destruct()` | `(principal-destruct? p)` | `principal` → `Result<{ hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }, …>` |

What to know:

- **Hashing an integer hashes its 16 bytes, little-endian**, not the 32 bytes, big-endian, of Solidity's `abi.encodePacked`. A principal is hashed through its encoding, `to_consensus_buff(p)`.
- **`to_ascii` writes the text of the value.** On a number, its digits; on a buffer, its hex (`0x68656c6c6f.to_ascii()` is `ok("0x68656c6c6f")`, not `"hello"`); on a principal, its address. Clarity's `to-ascii?` on a number gives `"u5"`, which Lucid never writes.
- **`is_standard` tests the network, not the kind of principal.** It is true for a principal that can spend on this network (SP or SM on mainnet, ST or SN on a testnet), a contract included.
- **`destruct` aborts on a contract name longer than 40 characters.** Only a principal stored before epoch 4.1 can hold such a name, and `from_consensus_buff<principal>` decodes such a principal to `none`.
- **The aborts stop the transaction**, as an overflow does: check the value first when it comes from a user.

The receiver must have the type that the method reads, and the compiler says what to write otherwise:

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

## The value or the error of a Result

`r.ok()` is the value of a `Result` as an optional, `none` for an `err`; `r.err()` is its error, `none` for an `ok`. With `??`, `?? return` and `!`, they read either side.

```lucid
contract Escrow {
    const ERR_PAID = err(200);

    private fn settle(id: uint): Result<uint, uint> {
        if id == 0 {
            return err(404);
        }
        return ok(id * 10);
    }

    // The amount settled, or 0.
    readonly fn amount(id: uint): uint {
        return settle(id).ok() ?? 0;
    }

    // The error code of a settlement that failed, or leave with ERR_PAID.
    readonly fn refund_code(id: uint): Result<uint, uint> {
        let code = settle(id).err() ?? return ERR_PAID;
        return ok(code);
    }
}
```

```clarity
(define-read-only (amount (id uint))
  (match (settle id) lucid-ok-0 lucid-ok-0 lucid-unused-1 u0))

(define-read-only (refund-code (id uint))
  (let ((code (unwrap-err! (settle id) ERR_PAID)))
    (ok code)))
```

| Lucid | Clarity |
|---|---|
| `r.ok() ?? d`, `r.err() ?? d` | `(match r v v w d)`, `(match r w d e e)`: `d` evaluated only for the other side |
| `r.err() ?? return e` | `(unwrap-err! r e)` |
| `r.err()!` | `(unwrap-err-panic r)`: aborts on `ok(…)` |
| `r.ok()`, `r.err()` elsewhere | `(match r v (some v) w none)`, `(match r w none e (some e))` |

For the value, `r!`, `r?` and `r ?? return e` already read it: `r.ok()!` and `r.ok() ?? return e` are refused with these forms. A `match` needs both types of the `Result`, so `.ok()` on a function that only returns `ok(…)` is refused: use `!` there.

## Bitwise operators and powers

The bitwise primitives and `pow` are operators on an `int` or a `uint`, as in Rust, Solidity and TypeScript.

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

(define-read-only (can-mint (who principal))
  (not (is-eq (bit-and (default-to u0 (map-get? roles who)) (bit-or ADMIN MINTER)) u0)))

(define-read-only (base-units (tokens uint))
  (* tokens (pow u10 DECIMALS)))
```

| Lucid | Clarity |
|---|---|
| `a & b`, `a \| b` | `(bit-and a b)`, `(bit-or a b)`; `a & b & c` is one call |
| `a ^ b` | `(xor a b)`; `a ^ b ^ c` is `(bit-xor a b c)` |
| `~a` | `(bit-not a)` |
| `a << n`, `a >> n` | `(bit-shift-left a n)`, `(bit-shift-right a n)`; `n` is a `uint` |
| `a ** b` | `(pow a b)` |
| `x &= e;`, `x \|= e;`, `x ^= e;`, `x <<= n;`, `x >>= n;` | `x = x op e`, on a `state` variable ([Compound assignments](storage.md#compound-assignments)) |

The precedence is that of Rust, with the `**` of Solidity and JavaScript above `*`: `a & MASK == 0` is `(a & MASK) == 0`, and `1 << n + 1` is `1 << (n + 1)`. `-x ** 2` reads differently in Python and in Solidity, so it is refused:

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

- **`^` is an exclusive or**, never a power: `10 ^ 6` is 12. The warning [`xor-power`](warnings.md#xor-power) reports it.
- **A shift wraps.** Clarity takes the amount modulo 128 and drops the bits that leave on the left, without an abort; a literal amount of 128 or more is refused.
- **`**` aborts on overflow**, as `*` does, and on a negative exponent.
- **On booleans**, write `&&`, `||` and `!=`: `&`, `|` and `^` are refused there.

## Signatures, Bitcoin and principals

The roots `secp256k1`, `secp256r1`, `ed25519`, `bitcoin` and `principal` check a signature, read a Bitcoin transaction or build a principal, their arguments in the order Clarity takes them.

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

(define-read-only (first-output (tx-bytes (buff 4096)))
  (let ((output (unwrap! (get-bitcoin-tx-output? tx-bytes u0) ERR_OUTPUT)))
    (ok { amount: (get amount output), txid: (get txid output) })))
```

| Lucid | Clarity | Result |
|---|---|---|
| `secp256k1.verify(hash, signature, key)` | `(secp256k1-verify hash signature key)` | `bool`; `signature` of 64 or 65 bytes, `key` compressed, 33 bytes |
| `secp256k1.recover(hash, signature)` | `(secp256k1-recover? hash signature)` | `Result<Buff<33>, uint>`, the key that signed |
| `secp256k1.decompress(key)` | `(secp256k1-decompress? key)` | `Result<Buff<65>, uint>` |
| `secp256r1.verify(hash, signature, key)` | `(secp256r1-verify hash signature key)` | `bool`; the P-256 curve of passkeys |
| `ed25519.verify(message, signature, key)` | `(ed25519-verify message signature key)` | `bool`; `key` of 32 bytes |
| `bitcoin.tx_output(tx_bytes, vout)` | `(get-bitcoin-tx-output? tx_bytes vout)` | `Result<{ amount: uint, script: Buff<1024>, txid: Buff<32> }, uint>` |
| `bitcoin.verify_merkle_proof(leaf, root, index, count, siblings)` | `(verify-merkle-proof leaf root index count siblings)` | `bool` |
| `contract.hash(p)` | `(contract-hash? p)` | `Result<Buff<32>, uint>`, the hash of the code of a contract |
| `principal.construct(version, bytes)`, `principal.construct(version, bytes, name)` | `(principal-construct? version bytes)`, with `name` | `Result<principal, { error_code: uint, value: principal? }>` |
| `principal.of(key)` | `(principal-of? key)` | `Result<principal, uint>`, the principal of a key on this network |

What to know:

- **`secp256k1.verify` and `secp256r1.verify` take the digest**, as `claim` does with `signed.sha256()`; `ed25519.verify` takes the message itself.
- **The txid of `bitcoin.tx_output` is in internal byte order**, ready for `bitcoin.verify_merkle_proof`; block explorers show it reversed.
- **`error_code`**, the field that `principal.construct` returns, is written between backticks in Lucid: ``e.`error_code` ``.

## `clarity::`

`clarity::name(…)` calls a Clarity function by its name, `-` written `_`. Every primitive has a Lucid form, so its use is to give a native function to `map`, `filter` or `fold`, which a method cannot be.

```lucid
readonly fn flags(all: List<uint, 8>): uint {
    return all.fold(clarity::bit_or, 0);
}

readonly fn digests(items: List<Buff<32>, 4>): List<Buff<32>, 4> {
    return items.map(clarity::`sha512/256`);
}
```

```clarity
(define-read-only (flags (all (list 8 uint)))
  (fold bit-or all u0))

(define-read-only (digests (items (list 4 (buff 32))))
  (map sha512/256 items))
```

Backticks give the exact name, which a name with `?`, `!`, `/` or an operator needs. A form whose arguments are not all values, such as `map-set` or `as-contract?`, is refused with its Lucid form; a `clarity { … }` block holds any Clarity as written ([Contracts](contracts.md)).
