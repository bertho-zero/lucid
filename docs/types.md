# Values and types

Lucid has the types of Clarity, spelled the Lucid way, and the compiler checks them before Clarinet does, in the terms of the source.

## Types

Each Clarity type has a Lucid spelling. A `struct` names a tuple type; the Clarity writes the tuple out wherever the struct stands.

| Lucid | Clarity | Values |
|---|---|---|
| `uint`, `int` | `uint`, `int` | 128-bit integers, unsigned and signed: `5`, `-5` |
| `bool` | `bool` | `true`, `false` |
| `principal` | `principal` | An account or a contract: `tx.sender`, `'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE`, `.vault`; for a `Trait<I>` parameter `t`, `contract.of(t)` ([A trait as a parameter](imports.md#a-trait-as-a-parameter)) |
| `Buff<N>` | `(buff N)` | At most `N` bytes: `0x00ff` |
| `Ascii<N>`, `Utf8<N>` | `(string-ascii N)`, `(string-utf8 N)` | At most `N` characters: `"gold"`, `u"caf\u{e9}"` |
| `List<T, N>` | `(list N T)` | At most `N` elements: `[1, 2, 3]` |
| `{ a: T, b: U }` | `{ a: T, b: U }` | A tuple: `{ a: 1, b: true }` |
| `T?` | `(optional T)` | `some(x)` or `none` |
| `Result<T, E>` | `(response T E)` | `ok(x)` or `err(e)` |

```lucid
contract Market {
    struct Offer { seller: principal, price: uint, memo: Buff<34>? }

    map offers: Map<uint, Offer>;

    public fn offer(id: uint, price: uint, memo: Buff<34>?): Result<bool, uint> {
        offers[id] = { seller: tx.sender, price: price, memo: memo };
        return ok(true);
    }

    readonly fn offer_of(id: uint): Offer? {
        return offers[id];
    }
}
```

```clarity
(define-map offers uint { seller: principal, price: uint, memo: (optional (buff 34)) })

(define-public (offer (id uint) (price uint) (memo (optional (buff 34))))
  (begin
    (map-set offers id { seller: tx-sender, price: price, memo: memo })
    (ok true)))
```

The `N` of a sequence type is a maximum: an `Ascii<32>` holds 0 to 32 characters, and the compiler refuses a longer value where it is passed or stored. Arithmetic never wraps: an overflow, an underflow or a division by zero aborts the transaction. `int` and `uint` do not mix; `n.to_uint()` and `n.to_int()` convert, and abort when the value does not fit.

## Integer literals

An integer literal without a suffix is an `int`, as in Clarity, except where its position expects a `uint`: a `uint` parameter, variable or field, the other operand of an operator, the declared return type. There it is a `uint`, and the Clarity writes `u`.

```lucid
contract Counter {
    const ERR_ZERO = err(100);

    state total: uint = 0;

    public fn add(amount: uint): Result<uint, uint> {
        require(amount > 0, ERR_ZERO);
        total += amount * 2;
        return ok(total);
    }
}
```

```clarity
(define-constant ERR_ZERO (err u100))

(define-data-var total uint u0)

(define-public (add (amount uint))
  (begin
    (asserts! (> amount u0) ERR_ZERO)
    (var-set total (+ (var-get total) (* amount u2)))
    (ok (var-get total))))
```

A `const` or a `let` without an annotation takes the type its uses ask for: `ERR_ZERO` is `(err u100)` because it leaves a function that returns `Result<…, uint>`. A name has one type, and a negative literal is never a `uint`:

<!-- lucid program Bad.luc
contract Bad {
    const STEP = 5;
    state total: uint = 0;
    state drift: int = 0;
    state count: uint = 0;
    public fn f(): Result<bool, uint> {
        drift = drift + STEP;
        count = -1;
        total = total + STEP;
        return ok(true);
    }
}
-->
```text
Bad.luc:7:25: error: `+` expects operands of the same type: int on one side, uint here; this value comes from a literal without suffix, read as a uint because another of its uses requires it: the same literal cannot be an int here and a uint elsewhere. Annotate the declaration (`: int`) or separate the two uses
 7 |         drift = drift + STEP;
   |                         ^^^^
Bad.luc:8:17: error: assignment of `count`: the state variable is declared uint, but this value is of type int; a negative literal cannot be a uint
 8 |         count = -1;
   |                 ^^
```

Since the type of an unannotated constant follows its uses, it can change when the code around it does. `const FEE = 10;` used only in `print(FEE)` is an `int`, and becomes a `uint` the day it is added to a `uint`, which changes the event that `print` emits. To fix the type, annotate the constant, `const FEE: uint = 10;`, or write the suffix, `10u`. The suffix is also needed where the compiler cannot see the type: in a `clarity` block, and next to the result of a Clarity dependency given without its interface, since nothing says whether it is an `int` or a `uint`: Clarinet refuses the generated contract otherwise.

## Optionals and responses

`T?` is a value that may be absent, `some(x)` or `none`: a map read gives one. `Result<T, E>` is the outcome of an operation that may fail, `ok(x)` or `err(e)`: a public function returns one, and so do `stx.transfer` and the operations of a token. To reach the value inside, the code says what happens in the other case.

<!-- lucid context: const ERR_UNKNOWN = err(404); const SELLER = tx.sender; map prices: Map<uint, uint>; public fn set_price(id: uint, price: uint): Result<bool, uint> { require(contract.caller == SELLER, err(100)); prices[id] = price; return ok(true); } -->
```lucid
public fn buy(id: uint, tip: uint?): Result<uint, uint> {
    let price = prices[id] ?? return ERR_UNKNOWN;
    let total = price + (tip ?? 0);
    stx.transfer(total, tx.sender, SELLER)?;
    return ok(total);
}
```

```clarity
(define-public (buy (id uint) (tip (optional uint)))
  (let ((price (unwrap! (map-get? prices id) ERR_UNKNOWN))
        (total (+ price (default-to u0 tip))))
    (try! (stx-transfer? total tx-sender SELLER))
    (ok total)))
```

`?? return e` leaves the function with `e` when the value is absent, `?? d` gives a default, and `?` passes the `none` or the error on to the caller. `x!` forces the value and aborts the transaction when there is none. [Reporting errors](errors.md) teaches each of them; `match` and `if let` handle both cases. A statement cannot drop a response: handle it with one of these forms, or with `let _ = …;` to ignore it on purpose.

In a message, `_` stands for a side that Clarity cannot determine: `none` is a `_?`, and `ok(true)` alone a `Result<bool, _>`.

## `match`

`match` takes both cases of an optional, `some(v)` and `none`, or of a response, `ok(v)` and `err(e)`, and gives the value of the branch taken. The memo of a SIP-010 transfer is printed only when there is one:

<!-- lucid context: const ERR_NOT_TOKEN_OWNER = err(4); token clarity_coin: Fungible; public fn mint(amount: uint): Result<bool, uint> { return clarity_coin.mint(amount, tx.sender); } -->
```lucid
public fn transfer(
    amount: uint,
    sender: principal,
    recipient: principal,
    memo: Buff<34>?,
): Result<bool, uint> {
    require(tx.sender == sender || contract.caller == sender, ERR_NOT_TOKEN_OWNER);
    clarity_coin.transfer(amount, sender, recipient)?;
    match memo {
        some(to_print) => print(to_print),
        none => 0x,
    };
    return ok(true);
}
```

```clarity
(define-public (transfer (amount uint) (sender principal) (recipient principal) (memo (optional (buff 34))))
  (begin
    (asserts! (or (is-eq tx-sender sender) (is-eq contract-caller sender)) ERR_NOT_TOKEN_OWNER)
    (try! (ft-transfer? clarity-coin amount sender recipient))
    (match memo to-print (print to-print) 0x)
    (ok true)))
```

The two branches come in either order. The subject is evaluated once, and each binding exists only in its branch. A branch is an expression, a tuple included, or a block; on a response, `match r { ok(v) => v, err(code) => code + 1000 }` is `(match r v v code (+ code u1000))`. `print(x)` emits an event with `x` and returns `x`. A `match` used as a statement, as here, is followed by `;` when its branches are values ([Statements in branches](control-flow.md#statements-in-branches)).

## Type aliases

`type Name = T;` gives a type a name. It is a synonym, not a new type, and it stands wherever a type does: a parameter, a result, a map, a field, another alias.

```lucid
contract Tips {
    type Memo = Buff<34>?;
    type Tip = { sender: principal, amount: uint, memo: Memo };

    map tips: Map<uint, Tip>;
    state count: uint = 0;

    public fn tip(amount: uint, memo: Memo): Result<uint, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        count += 1;
        tips[count] = { sender: tx.sender, amount: amount, memo: memo };
        return ok(count);
    }

    readonly fn last(): Tip? {
        return tips[count];
    }
}
```

```clarity
(define-map tips uint { sender: principal, amount: uint, memo: (optional (buff 34)) })

(define-data-var count uint u0)

(define-public (tip (amount uint) (memo (optional (buff 34))))
```

Nothing is emitted for an alias: each use is replaced by its type, and the published interface shows the type in full. A diagnostic names the alias, then the type it stands for: `Memo (Buff<34>?)`. A file shares its aliases as it shares its structs, `import { Memo } from "./types/Tips.luc";` ([Modules](imports.md#modules-sharing-structs-and-constants)), except an alias that holds a `Trait<I>`. An alias has no parameters: Lucid has no generics.

## What the type checker checks

The compiler checks the types of the whole contract before Clarinet sees it, and reports each error at the faulty expression, in Lucid types. Here, four errors of one contract:

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;
    token coin: Fungible;
    state total: uint = 0;

    readonly fn f(b: uint): Result<uint, uint> {
        return some(b);
    }
    readonly fn g(a: uint, step: int): uint {
        return a + step;
    }
    public fn withdraw(who: principal): Result<uint, uint> {
        let v = balances[who]?;
        return ok(v);
    }
    public fn mint(to: principal): Result<bool, uint> {
        coin.mint(1, to);
        return ok(true);
    }
}
-->
```text
Vault.luc:7:16: error: return type: `f` is declared to return Result<uint, uint>, but this value is of type uint?; a response is written `ok(…)` or `err(…)`
 7 |         return some(b);
   |                ^^^^^^^
Vault.luc:10:20: error: `+` expects operands of the same type: uint on one side, int here; convert with `step.to_uint()`
 10 |         return a + step;
    |                    ^^^^
Vault.luc:13:17: error: `?` on an optional value makes the function return none, but `withdraw` is declared to return Result<uint, uint>. Choose the exit value with `?? return err(…)`, give a default with `?? default`, or force with `!`
 13 |         let v = balances[who]?;
    |                 ^^^^^^^^^^^^^^
Vault.luc:17:9: error: ignored response: this statement returns a Result<bool, uint> that nothing handles. Clarity refuses a response left in the middle of a block: handle it with `?`, `?? return e`, `!`, `match` or `let _ = …;`
 17 |         coin.mint(1, to);
    |         ^^^^^^^^^^^^^^^^
```

Every value a function can return is checked against its declared type: the final value, each branch, and each early exit of `require`, `?? return`, a guard or `?`. The declared type is then erased, since a Clarity function declares none: the published interface gives the type that Clarity infers from the body. `private fn name(): Ascii<32> { return "lucid"; }` is an `Ascii<5>` for its callers.

It also refuses a recursion, at the call that closes the cycle ([Recursion](contracts.md#recursion)).

The type checker never refuses a program that Clarinet accepts. What it cannot see, it leaves to Clarinet, which validates the whole Clarity afterwards: the content of a `clarity` block, the result of a Clarity dependency given without its interface, the conformance of a contract to a trait.

## Read-only functions

A `readonly fn` writes nothing. Clarity checks it before deployment, and the compiler checks it first, at the operation that writes, following the calls to other functions:

<!-- lucid program Vault.luc
contract Vault {
    map seen: Map<principal, bool>;
    const ORACLE = .oracle;
    private fn save(who: principal): bool {
        return seen.insert(who, true);
    }
    private fn record(who: principal): bool {
        return save(who);
    }
    readonly fn check(who: principal): bool {
        return record(who);
    }
    readonly fn visits(who: principal): uint {
        seen.delete(who);
        return ORACLE.price(1);
    }
}
-->
```text
Vault.luc:11:16: error: `record(who)` writes: `record` (line 7) calls `save` (line 4), which inserts into map `seen` at line 5, but `check` is declared readonly: a readonly function writes nothing. Declare it `public` or `private`
 11 |         return record(who);
    |                ^^^^^^^^^^^
Vault.luc:14:9: error: `seen.delete(who)` deletes from map `seen`, but `visits` is declared readonly: a readonly function writes nothing. Declare it `public` or `private`
 14 |         seen.delete(who);
    |         ^^^^^^^^^^^^^^^^
Vault.luc:15:16: error: `ORACLE.price(1)` calls `.oracle` through constant `ORACLE`, but `visits` is declared readonly: a readonly function writes nothing, and Clarity counts a call through a constant as a write, like a call through a trait: import the contract, `import oracle from .oracle;`, and call `oracle.price(…)`, or declare `visits` `public` or `private`
 15 |         return ORACLE.price(1);
    |                ^^^^^^^^^^^^^^^
```

Clarity counts as a write:

- an assignment, `m.insert`, `m.delete`, `m.set`, the `mint`, `burn` and `transfer` of a token, `stx.transfer`, `stx.transfer_memo` and `stx.burn`, in any form, `clarity` blocks included;
- a call of a function of the contract that writes, however deep the write, and such a function given to `map`, `filter` or `fold`;
- a call through a trait, or through a constant that holds a contract: the contract called is known only when the function runs;
- a call of a public function of another contract, whatever it does.

A write counts wherever it stands, even in a branch that never runs: Clarity reads the code, it does not run it. Reads, `print`, a function of the contract that writes nothing, and a read-only function of another contract called by its import, `oracle.price(1)`, are allowed.
