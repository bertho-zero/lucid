# Contracts

A source file holds one `contract`, and each of its declarations becomes a definition of the deployed Clarity contract: its constants, its data, its tokens and its functions.

## A contract

`contract Name { … }` holds the declarations of one contract. Each publishes one Clarity definition, under its name converted to kebab-case ([Naming](naming.md)).

```lucid
contract Raffle {
    const OWNER = tx.sender;
    const PRICE = 1_000_000;
    const ERR_CLOSED = err(100);
    const ERR_OWNER_ONLY = err(101);

    state open: bool = true;
    map tickets: Map<principal, uint>;

    public fn buy(count: uint): Result<uint, uint> {
        require(open, ERR_CLOSED);
        stx.transfer(count * PRICE, tx.sender, contract.self)?;
        tickets[tx.sender] = (tickets[tx.sender] ?? 0) + count;
        return ok(count);
    }

    public fn close(): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        open = false;
        return ok(true);
    }

    readonly fn tickets_of(who: principal): uint {
        return tickets[who] ?? 0;
    }
}
```

```clarity
(define-constant PRICE u1000000)

(define-data-var open bool true)

(define-map tickets principal uint)

(define-read-only (tickets-of (who principal))
  (default-to u0 (map-get? tickets who)))
```

| Lucid declaration | Clarity |
|---|---|
| `const X = e;` | `define-constant` |
| `state x: T = e;` | `define-data-var` |
| `map m: Map<K, V>;` | `define-map` |
| `fungible n: Token;`, `nonfungible n: Token<ID>;` | `define-fungible-token`, `define-non-fungible-token` ([Tokens](storage.md#tokens)) |
| `public fn`, `readonly fn`, `private fn` | `define-public`, `define-read-only`, `define-private` |
| `struct S { … }`, `type T = …;` | Nothing: the type is written out wherever it stands |
| `trait t { … }` | `define-trait` ([Traits](imports.md#traits)) |
| `init { … }` | Its statements, after every definition ([Code run at deployment](#code-run-at-deployment)) |
| `clarity { … }` | The Clarity forms, as written |

The label names the source, not the deployed contract: a project deploys it under its `name` in `lucid.json`, and a contract compiled alone under its label converted, `Raffle` as `raffle` ([Deployment name](naming.md#deployment-name)). The imports and `implements`, before the declarations, are the subject of [Imports and traits](imports.md).

## Public, read-only and private functions

A `public fn` is called in a transaction, by an account or another contract. A `readonly fn` only reads, and can be called without a transaction. A `private fn` is called only by the contract itself.

```lucid
contract Shop {
    const SELLER = tx.sender;

    state sold: uint = 0;

    private fn fee_of(price: uint): uint {
        return price / 100;
    }

    readonly fn total_of(price: uint): uint {
        return price + fee_of(price);
    }

    public fn buy(price: uint): Result<uint, uint> {
        let total = total_of(price);
        stx.transfer(total, tx.sender, SELLER)?;
        sold += 1;
        return ok(total);
    }
}
```

```clarity
(define-private (fee-of (price uint))
  (/ price u100))

(define-read-only (total-of (price uint))
  (+ price (fee-of price)))

(define-public (buy (price uint))
  (let ((total (total-of price)))
    (try! (stx-transfer? total tx-sender SELLER))
    (var-set sold (+ (var-get sold) u1))
    (ok total)))
```

A public function returns a `Result`: `ok` keeps what it wrote, `err` undoes it all ([What an exit undoes](errors.md#what-an-exit-undoes)). A read-only function writes nothing, nor does anything it calls; the compiler checks it ([Read-only functions](types.md#read-only-functions)). A private function returns any type; when it returns an `err`, what it wrote stands, unless the public function that called it returns an `err` too.

## Code run at deployment

`init { … }` holds what the contract does once, when it is deployed: register its first administrator, mint a supply, send an event. Its statements are those of a function body, with the deployer as `tx.sender`.

```lucid
contract Shares {
    const OWNER = tx.sender;
    const ERR_ADMIN_ONLY = err(100);

    fungible share: Token(max_supply: 1_000_000);
    map admins: Map<principal, bool>;

    init {
        admins[OWNER] = true;
        share.mint(250_000, OWNER)?;
        print({ event: "deployed", owner: OWNER });
    }

    public fn add_admin(who: principal): Result<bool, uint> {
        require(admins[contract.caller] ?? false, ERR_ADMIN_ONLY);
        admins[who] = true;
        return ok(true);
    }
}
```

```clarity
(map-set admins OWNER true)

(try! (ft-mint? share u250000 OWNER))

(print { event: "deployed", owner: OWNER })
```

`init` runs after every declaration, wherever it is written: its forms come last in the Clarity, so every constant and every initial value is computed first, and none sees what `init` writes, even one written below it. A contract has one `init`, which takes no arguments: a deployment gives none.

An exit stops the deployment: `require`, `x?`, `x ?? return e` and `x!` are written as in a function, and when one leaves, the contract is not created and nothing that `init` did remains ([Exits in `init`](control-flow.md#exits-in-init)). `init` has no result: `return` cannot leave it, and its block ends without a value. A `Result` that it does not handle is refused, as in a function; `let _ = f();` ignores one on purpose, and then an `err` stops nothing: what `init` did before stays, and so does what a private function wrote before it returned the `err`. A public function of the contract that returns an `err` undoes its own writes, as in any call.

A deployment is a transaction, and its post-conditions apply to what `init` moves: in deny mode, a transfer of the deployer's STX that no post-condition covers aborts the deployment.

`init` is a word of the language only there, before `{`: `public fn init()` is a function like any other, and `init()` calls it, from `init` too.

## Recursion

Clarity has no recursion: a function cannot call itself, directly or through other functions. The compiler refuses the call that closes the cycle, and names the cycle:

```lucid error
contract Ladder {
    readonly fn steps(n: uint): uint {
        if n == 0 {
            return 0;
        }
        return 1 + down(n);
    }

    private fn down(n: uint): uint {
        return steps(n - 1);
    }
}
```

```text
Ladder.luc:10:16: error: recursive call `steps → down → steps`: Clarity has no recursion, and refuses a function that calls itself, directly or through other functions; a list is walked with `map`, `filter` or `fold`
 10 |         return steps(n - 1);
    |                ^^^^^^^^^^^^
```

A list is walked with `map`, `filter` and `fold` instead ([Lists](lists.md)); a function given to them counts as called. A constant, a `state` or the supply cap of a token cannot read itself either, through a function that reads it: `const LIMIT: uint = limit();`, with `limit` returning `LIMIT`, is a circular definition.

Clarity finds the cycles by the names that each definition writes, wherever they stand, and some of those names are no call. A function named like the property of a block that it reads, or `optional` with a parameter of type `uint?`, which Clarity writes `(optional uint)`, is a recursion for Clarity. The compiler says so, and another name is enough:

```lucid error
contract Clock {
    readonly fn time(height: uint): uint? {
        return block.info(height).time;
    }
}
```

```text
Clock.luc:3:35: error: Clarity reads the property `time` as the function `time` (line 2), and so sees a recursion, `time → time`, which it refuses: rename the function, `block_time` for example
 3 |         return block.info(height).time;
   |                                   ^^^^
```

## Comments

`//` starts a comment that runs to the end of the line, and `/* … */` a block comment. Block comments nest, as in Rust, so that code that already holds one can be commented out whole. Comments are not copied to the Clarity; `///` documents the declaration that follows it ([Documenting a contract](documentation.md)).

```lucid
contract Vault {
    // The balance of `who`, in µSTX.
    readonly fn balance(who: principal): uint {
        return stx.balance_of(who);
    }

    /*
    readonly fn old_balance(who: principal): uint {
        return stx.balance_of(who); /* before the cap */
    }
    */
}
```

Since they nest, a `/*` in the text of a comment opens another one, which needs its own `*/`. Here, the `/*` of `src/*.luc` is closed by the `*/` meant for the first comment, which stays open:

```lucid error
contract Vault {
    /* Sources: src/*.luc
    readonly fn f(): uint { return 1u; }
    */
}
```

```text
Vault.luc:2:5: error: unterminated comment: comments nest, and the `/*` at line 2, column 20 opens a comment inside this one; each `/*` needs its own `*/`
 2 |     /* Sources: src/*.luc
   |     ^
```

## Trailing commas

A list that a parenthesis, a bracket or a brace closes can end with a comma, so that a list written one item per line ends like its other lines. `lucidc fmt` writes that comma when it breaks a list over several lines; it changes nothing in the Clarity.

```lucid
contract Escrow {
    const ERR_ZERO = err(100);

    struct Deposit { beneficiary: principal, amount: uint, release_height: uint }
    map deposits: Map<principal, Deposit>;

    public fn deposit_for_release(
        beneficiary: principal,
        amount: uint,
        release_height: uint,
    ): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        stx.transfer(amount, tx.sender, contract.self)?;
        deposits[tx.sender] = {
            beneficiary: beneficiary,
            amount: amount,
            release_height: release_height,
        };
        return ok(true);
    }

    readonly fn deposit_of(owner: principal): Deposit? {
        return deposits[owner];
    }
}
```

```clarity
(define-public (deposit-for-release (beneficiary principal) (amount uint) (release-height uint))
  (begin
    (asserts! (> amount u0) ERR_ZERO)
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set deposits tx-sender { beneficiary: beneficiary, amount: amount, release-height: release-height })
    (ok true)))
```

A list that no bracket closes takes no final comma: `implements A, B`, the allowances after `with`. Nor do the arguments of a type between angle brackets, `Map<K, V>`, whose number is fixed.
