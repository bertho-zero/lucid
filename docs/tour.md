# A tour of Lucid

Lucid compiles to Clarity, the language that Stacks runs. This tour shows each part of the language in a few lines, with the Clarity it becomes where that helps, and links to the page that teaches it. [Getting started](getting-started.md) installs the compiler; the [playground](https://bertho-zero.github.io/lucid/playground/) compiles Lucid in the browser.

## A contract

A source file holds one `contract`. A `public fn` is called in a transaction and may write, a `readonly fn` only reads, and a `private fn` is called from the contract itself. Names are written in snake_case and published in kebab-case.

```lucid
contract Counter {
    state count: uint = 0;

    public fn increment(): Result<uint, uint> {
        count += 1;
        return ok(count);
    }

    readonly fn get_count(): uint {
        return count;
    }
}
```

```clarity
(define-data-var count uint u0)

(define-public (increment)
  (begin
    (var-set count (+ (var-get count) u1))
    (ok (var-get count))))

(define-read-only (get-count)
  (var-get count))
```

More: [Contracts, imports and traits](contracts.md#a-contract), [Naming](naming.md).

## Maps

A `state` variable holds one value, as `count` above; a `map` holds entries by key. `m[k]` reads an entry, an optional since the key may be absent, `?? 0` gives a default, and `m[k] = v` writes it.

```lucid
map votes: Map<principal, uint>;

public fn vote(weight: uint): Result<uint, uint> {
    votes[tx.sender] = (votes[tx.sender] ?? 0) + weight;
    return ok(weight);
}
```

```clarity
(define-public (vote (weight uint))
  (begin
    (map-set votes tx-sender (+ (default-to u0 (map-get? votes tx-sender)) weight))
    (ok weight)))
```

More: [Storage](storage.md).

## Types

The types are those of Clarity, written the Lucid way: `uint`, `int`, `bool`, `principal`, `Buff<34>`, `Ascii<32>`, `Utf8<256>`, `List<T, N>`, tuples `{ name: T }` and structs. `T?` is an optional, `some(x)` or `none`, and `Result<T, E>` a response, `ok(x)` or `err(e)`.

The compiler checks the types before Clarinet does, and answers in Lucid terms. A map read gives an optional, not the value:

<!-- lucid program Prices.luc
contract Prices {
    map prices: Map<Ascii<32>, uint>;

    public fn set_price(name: Ascii<32>, price: uint): Result<bool, uint> {
        prices[name] = price;
        return ok(true);
    }

    readonly fn price_of(name: Ascii<32>): uint {
        return prices[name];
    }
}
-->
```text
Prices.luc:10:16: error: return type: `price_of` is declared to return uint, but this value is of type uint?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`
 10 |         return prices[name];
    |                ^^^^^^^^^^^^
```

More: [Values and types](types.md).

## Errors

`const` declares a value fixed at deployment, and an error is a constant declared with `err(…)`. `require(c, e)` leaves the function with `e` when `c` is false, `x ?? return e` leaves with `e` when `x` is `none`, and `x?` passes the error of `x` on to the caller.

<!-- lucid context: const SELLER = tx.sender; map prices: Map<uint, uint>; public fn set_price(id: uint, price: uint): Result<bool, uint> { require(contract.caller == SELLER, err(100)); prices[id] = price; return ok(true); } -->
```lucid
const ERR_UNKNOWN = err(404);
const ERR_ZERO = err(400);

public fn buy(id: uint, quantity: uint): Result<uint, uint> {
    require(quantity > 0, ERR_ZERO);
    let price = prices[id] ?? return ERR_UNKNOWN;
    stx.transfer(price * quantity, tx.sender, SELLER)?;
    return ok(price * quantity);
}
```

```clarity
(define-public (buy (id uint) (quantity uint))
  (begin
    (asserts! (> quantity u0) ERR_ZERO)
    (let ((price (unwrap! (map-get? prices id) ERR_UNKNOWN)))
      (try! (stx-transfer? (* price quantity) tx-sender SELLER))
      (ok (* price quantity)))))
```

A public function that returns `err` undoes its writes. `x!` forces the value and aborts the transaction without an error code; the compiler warns about it. More: [Reporting errors](errors.md).

## `if` and `match`

`if` and `match` are values when their branches end with one, and statements otherwise. `match` takes both cases of an optional, `some` and `none`, or of a response, `ok` and `err`.

<!-- lucid context: map points: Map<principal, uint>; public fn earn(amount: uint): Result<bool, uint> { points[tx.sender] = (points[tx.sender] ?? 0) + amount; return ok(true); } -->
```lucid
readonly fn tier(who: principal): Ascii<6> {
    return match points[who] {
        some(p) => if p >= 1_000 { "gold" } else { "silver" },
        none => "none",
    };
}
```

A branch can also leave the function: `if c { return e; }` is a guard, the same exit as `require(!c, e)`. More: [Control flow](control-flow.md).

## Lists

Clarity has no loops. A list has a maximum length in its type, and `map`, `filter` and `fold` walk it with a function of the contract, given by its name. `xs[i]` reads an element, as an optional.

```lucid
private fn add(amount: uint, sum: uint): uint {
    return sum + amount;
}

readonly fn total(amounts: List<uint, 20>): uint {
    return amounts.fold(add, 0);
}
```

The function given to `fold` takes the element first, then the running value. More: [Lists](lists.md).

## Tokens

`fungible` declares a token, with an optional supply cap, and `nonfungible` an NFT. Their methods are the native operations of Clarity: `gold.mint` is `ft-mint?`, `gold.transfer` is `ft-transfer?`.

<!-- lucid context: const OWNER = tx.sender; const ERR_OWNER_ONLY = err(100); -->
```lucid
fungible gold: Token(max_supply: 1_000_000);

public fn mint(amount: uint, to: principal): Result<bool, uint> {
    require(contract.caller == OWNER, ERR_OWNER_ONLY);
    return gold.mint(amount, to);
}
```

```clarity
(define-fungible-token gold u1000000)
```

The supply starts at zero, and a mint beyond the cap aborts the transaction. More: [Storage](storage.md#tokens).

## Asset outflows

A contract pays from its own balance inside `as contract`, and `with` lists what may leave: here at most `amount` µSTX. If more leaves, the block fails and its effects are undone.

<!-- lucid context: const OWNER = tx.sender; const ERR_OWNER_ONLY = err(100); -->
```lucid
public fn pay(amount: uint, to: principal): Result<bool, uint> {
    require(contract.caller == OWNER, ERR_OWNER_ONLY);
    return as contract with stx(amount) {
        stx.transfer(amount, contract.self, to)?
    };
}
```

```clarity
(define-public (pay (amount uint) (to principal))
  (begin
    (asserts! (is-eq contract-caller OWNER) ERR_OWNER_ONLY)
    (as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract to)))))
```

`restrict assets of tx.sender with …` limits in the same way what the caller can lose in the calls of its block. More: [Asset outflows](assets.md).

## Calling contracts and traits

A contract imported by name is called through that name. A trait is imported from the contract that defines it, and a parameter of type `Trait<I>` takes any contract that implements it.

```lucid
import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
import oracle from .oracle;

contract Desk {
    readonly fn quote(id: uint, quantity: uint): uint {
        return oracle.price(id) * quantity;
    }

    public fn holdings(token: Trait<Sip010>): Result<uint, uint> {
        return token.get_balance(contract.self);
    }
}
```

```clarity
(define-read-only (quote (id uint) (quantity uint))
  (* (contract-call? .oracle price id) quantity))

(define-public (holdings (token <Sip010>))
  (contract-call? token get-balance current-contract))
```

`trait feed { … }` declares a trait, and `contract Coin implements Sip010 {` implements one. The compiler knows the SIP traits and the contracts that Clarinet provides, such as `pox-5` and `sbtc-token`. More: [Contracts, imports and traits](contracts.md).

## Doc comments

`///` documents the declaration that follows it, in Markdown. The compiler checks the names it gives: `[total]` links to a declaration, `@param` names a parameter, and `@error` lists an error the function returns.

<!-- lucid context: const ERR_ZERO = err(100); state total: uint = 0; -->
```lucid
/// Adds `amount` to the [total].
///
/// @param amount More than zero.
/// @error ERR_ZERO
public fn add(amount: uint): Result<uint, uint> {
    require(amount > 0, ERR_ZERO);
    total += amount;
    return ok(total);
}
```

By default the doc comments stay out of the Clarity; a project can publish them as `;;` comments. More: [Documenting a contract](documentation.md).

## Warnings

A warning flags code that compiles but often hides a mistake. Here `claim` means to take an identifier, but `insert` writes nothing when the identifier is taken, and its result, the only sign of it, is dropped:

<!-- lucid program Claims.luc
contract Claims {
    map owners: Map<uint, principal>;

    public fn claim(id: uint): Result<bool, uint> {
        owners.insert(id, tx.sender);
        return ok(true);
    }

    readonly fn owner_of(id: uint): principal? {
        return owners[id];
    }
}
-->
```text
Claims.luc:5:9: warning[unchecked-insert]: `owners.insert(id, tx.sender)` writes nothing if the key already exists, and its result (false in that case) is ignored. To write in every case: `owners[id] = tx.sender;`; to require a new key: `require(owners.insert(id, tx.sender), ERR)`; to ignore it on purpose: `let _ = owners.insert(id, tx.sender);`
 5 |         owners.insert(id, tx.sender);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

`--deny-warnings`, or `"deny_warnings": true` in `lucid.json`, turns warnings into errors; `@allow(name)` silences one where it is meant. More: [Warnings](warnings.md).

## What the tour leaves out

The [standard library](stdlib.md) gives the context of a call (`tx.sender`, `contract.caller`, `block.height`), STX transfers, hashes, conversions and signatures. A file without `contract` shares structs, type aliases and constants with the files that import it ([Modules](contracts.md#modules-sharing-structs-and-constants)). A `clarity { … }` block holds Clarity written as is.
