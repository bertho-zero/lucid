# Lucid for Solidity and TypeScript developers

Lucid reads like the languages you know: typed functions, `require`, structs, traits, `let`. The chain under it works otherwise: the published contract is Clarity, its source, which the Stacks node stores and runs as it is. This page gives what carries over, then each difference that changes how you write a contract.

## What carries over

```lucid
contract Counter {
    const LIMIT = 1_000;
    const TOO_MUCH = err(100);

    state count: uint = 0;

    public fn add(n: uint): Result<uint, uint> {
        require(count + n <= LIMIT, TOO_MUCH);
        count += n;
        print({ event: "added", n: n });
        return ok(count);
    }

    readonly fn current(): uint {
        return count;
    }
}
```

```clarity
(define-public (add (n uint))
  (begin
    (asserts! (<= (+ (var-get count) n) LIMIT) TOO_MUCH)
    (var-set count (+ (var-get count) n))
    (print { event: "added", n: n })
    (ok (var-get count))))
```

A `public fn` is an external function that may write; a `readonly fn` is a `view`; a `private fn` is internal. `print` is the event. A `trait` is an `interface`, which a contract `implements` and a parameter of type `Trait<I>` receives ([Traits](imports.md#traits)). A `library` of internal functions is a module: each contract that imports one of its functions holds a copy of it, as Solidity inlines an internal library function ([Functions of a module](imports.md#functions-of-a-module)). Tests keep their language: the Clarinet SDK runs the published Clarity from TypeScript ([Testing a project](guide-testing.md)).

## The constructor is `init`

`init { … }` runs once, at deployment, with the deployer as `tx.sender`: what a constructor does. A deployment passes no arguments, so it takes none; what the deployer would give is a constant of the source.

```lucid
const OWNER = tx.sender;

token share: Fungible;

init {
    share.mint(1_000_000, OWNER)?;
}
```

It runs after every declaration, wherever it is written: the initial values of `state` and the constants are set first, and none sees what `init` writes. An exit in `init`, `require` or `?`, stops the deployment as a revert stops a constructor: the contract is not created ([Code run at deployment](contracts.md#code-run-at-deployment)).

## Calling back: no function runs twice at once

Sending STX or a token runs no code at the receiver: there is no `receive` and no fallback. A function that is running cannot be called again before it returns: the node refuses the call (`CircularReference`), and a contract cannot call itself through a trait. The classic reentrancy, `withdraw` called again from the receiver before the balance is written, cannot happen. A contract that you call can still call another public function of yours while yours runs: write your state before calling out, as you would in Solidity.

## No unbounded loops

Clarity has no loop statement and no recursion. A list is walked by `map`, `filter` and `fold`, and its type bounds its length, so that the cost of a call can be analysed before it runs:

```lucid
contract Totals {
    private fn add(item: uint, total: uint): uint {
        return total + item;
    }

    readonly fn sum(items: List<uint, 100>): uint {
        return items.fold(add, 0);
    }
}
```

```clarity
(define-read-only (sum (items (list 100 uint)))
  (fold add items u0))
```

A function that calls itself, directly or through others, is refused before deployment, at the call that closes the cycle ([Recursion](contracts.md#recursion)):

```lucid error
contract Countdown {
    private fn count(n: uint): uint {
        if n == 0 {
            return 0;
        }
        return count(n - 1);
    }
}
```

```text
Countdown.luc:6:16: error: recursive call `count → count`: Clarity has no recursion, and refuses a function that calls itself, directly or through other functions; a list is walked with `map`, `filter` or `fold`
 6 |         return count(n - 1);
   |                ^^^^^^^^^^^^
```

## Post-conditions

A Stacks transaction carries post-conditions: the assets that may leave each principal, STX, tokens and NFTs. The wallet or the app writes them, the user signs them with the transaction, and the transaction aborts if the contract moves anything else; in the default mode, `deny`, an asset that no post-condition names cannot move. The contract cannot change them ([Stacks documentation](https://docs.stacks.co/post-conditions/overview)).

Inside a contract, `restrict assets` gives the same guarantee to a call into code you do not control, and `as contract` lists what may leave the contract's own balance ([Asset outflows](assets.md)):

```lucid
contract Swapper {
    public fn swap(amount: uint): Result<uint, uint> {
        let received = restrict assets of tx.sender with stx(amount) { .dex.swap(amount)? }?;
        return ok(received);
    }
}
```

```clarity
(define-public (swap (amount uint))
  (let ((received (try! (restrict-assets? tx-sender ((with-stx amount)) (try! (contract-call? .dex swap amount))))))
    (ok received)))
```

## `contract.caller` is `msg.sender`; `tx.sender` is `tx.origin`

The names mislead. `contract.caller` is the principal that called the current function: the signer, or the contract between them, as `msg.sender` is. `tx.sender` is the principal that signed the transaction, whatever contracts stand in between, as `tx.origin` is. To check who may call a function, compare `contract.caller`:

```lucid
contract Vault {
    const OWNER = tx.sender;
    const NOT_OWNER = err(100);

    state paused: bool = false;

    public fn pause(): Result<bool, uint> {
        require(contract.caller == OWNER, NOT_OWNER);
        paused = true;
        return ok(true);
    }

    readonly fn is_paused(): bool {
        return paused;
    }
}
```

```clarity
(define-public (pause)
  (begin
    (asserts! (is-eq contract-caller OWNER) NOT_OWNER)
    (var-set paused true)
    (ok true)))
```

With `tx.sender`, any contract that the owner calls, a phishing one included, could pause the vault. `tx.sender` has its own uses: `stx.transfer` takes STX only from `tx.sender` (`err(4)` from any other principal), and inside `as contract` both become the contract. A real case: [Council.luc](../examples/Council.luc).

## Maps and variables, not storage slots

State is declared, each piece by its name: `state` for a variable, `map` for a mapping. A map has no key iteration and no length; a missing key reads as `none`, not as zero, and `??` gives the default:

```lucid
contract Likes {
    state total: uint = 0;
    map likes: Map<principal, uint>;

    public fn like(): Result<uint, uint> {
        let who = contract.caller;
        likes[who] = (likes[who] ?? 0) + 1;
        total += 1;
        return ok(total);
    }

    readonly fn likes_of(who: principal): uint {
        return likes[who] ?? 0;
    }
}
```

```clarity
(define-data-var total uint u0)

(define-map likes principal uint)

(define-public (like)
  (let ((who contract-caller))
    (map-set likes who (+ (default-to u0 (map-get? likes who)) u1))
    (var-set total (+ (var-get total) u1))
    (ok (var-get total))))
```

To list what a map holds, keep the keys in a list of bounded length, or let an indexer read the events.

## Responses, not revert

A public function returns `ok(value)` or `err(code)`. An `err` cancels every write of the call, as a revert does, even when a calling contract goes on; and the error is a value that callers read, a number in practice rather than a string. `require(c, ERR)` returns the error when `c` is false, and `x?` returns the error of `x`, as a `try` that rethrows ([Reporting errors](errors.md)):

```lucid
contract Shop {
    const SOLD_OUT = err(1);

    state stock: uint = 10;
    state sold: uint = 0;

    public fn buy(n: uint): Result<uint, uint> {
        sold += n;
        require(n <= stock, SOLD_OUT);
        stock -= n;
        return ok(stock);
    }
}
```

```clarity
(define-public (buy (n uint))
  (begin
    (var-set sold (+ (var-get sold) n))
    (asserts! (<= n (var-get stock)) SOLD_OUT)
    (var-set stock (- (var-get stock) n))
    (ok (var-get stock))))
```

`sold` is written before the check, and an `err(1)` undoes it. `x!` aborts the transaction with no error code; Lucid warns on it ([`unwrap-panic`](warnings.md#unwrap-panic)).

## Integers: `uint` and `int`, no decimals

Numbers are 128-bit integers, `uint` or `int`. An overflow, an underflow or a division by zero aborts the transaction; nothing wraps, so no SafeMath. There are no fractional numbers: amounts are counted in the smallest unit, microstacks for STX (1 STX = 1,000,000), and rates as numerators over a constant. A literal takes the type that its place asks for, `1` being a `uint` next to a `uint` ([Integer literals](types.md#integer-literals)). `a * b / c` aborts when `a * b` exceeds the largest `uint`, even if the quotient would not: the library of the examples, [lib/Math.luc](../examples/lib/Math.luc), gives it rounded down and rounded up, with the bound of each function.

## Principals

A `principal` is an account, `'SP…`, or a contract, `'SP….name`, or `.name` for a contract of the same deployer. There is no `address payable` and no value sent with a call: STX moves by `stx.transfer`, tokens by their own functions. `contract.self` is `address(this)`:

```lucid
contract Tip {
    public fn tip(to: principal, amount: uint): Result<bool, uint> {
        return stx.transfer(amount, tx.sender, to);
    }
}
```

```clarity
(define-public (tip (to principal) (amount uint))
  (stx-transfer? amount tx-sender to))
```

`stx.transfer` moves STX only from `tx.sender`. A token's `transfer`, by contrast, moves the tokens of whatever principal it names, with no approval to spend: the contract must check the caller first ([Tokens](storage.md#tokens)), and the compiler warns when it does not ([`unchecked-sender`](warnings.md#unchecked-sender)).

The standard library lists the rest: block and chain data, hashes, signatures, conversions ([Standard library](stdlib.md)).
