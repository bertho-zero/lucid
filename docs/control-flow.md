# Control flow

`if`, `if let` and `match` give a value or run statements, and `return` leaves the function. Clarity has neither loops nor jumps: each form becomes one Clarity expression.

## `if` and `else`

`if c { a } else { b }` is a value, as in Clarity: each branch ends with a value, and `else` is required. `else if` adds a condition.

```lucid
readonly fn fee(amount: uint): uint {
    return if amount >= 1_000_000 { amount / 100 } else if amount >= 1_000 { 10 } else { 1 };
}
```

```clarity
(define-read-only (fee (amount uint))
  (if (>= amount u1000000)
    (/ amount u100)
    (if (>= amount u1000)
      u10
      u1)))
```

## Guards

`if c { return e; }` leaves the function with `e` when `c` holds: the same exit as `require(!c, e)`. The branch may run statements before its `return`.

<!-- lucid context: state count: uint = 0; state log: uint = 0; readonly fn last_log(): uint { return log; } -->
```lucid
public fn deposit(amount: uint): Result<uint, uint> {
    if amount == 0 {
        return err(1);
    }
    count += amount;
    if amount > 100 {
        log = amount;
        return ok(0);
    }
    count += 1000;
    return ok(count);
}
```

```clarity
(define-public (deposit (amount uint))
  (begin
    (asserts! (not (is-eq amount u0)) (err u1))
    (var-set count (+ (var-get count) amount))
    (if (> amount u100)
      (begin
        (var-set log amount)
        (ok u0))
      (begin
        (var-set count (+ (var-get count) u1000))
        (ok (var-get count))))))
```

A guard without statements is an `asserts!`. In the body of the function, a guard with statements becomes an `if` whose `else` branch is the rest of the function, as hand-written Clarity does it; elsewhere, an `asserts!` around its statements. In a public function, a guard that leaves with `ok` keeps the writes made before it, and one that leaves with `err` undoes them ([What an exit undoes](errors.md#what-an-exit-undoes)).

## Statements in branches

An `if` or a `match` whose branches are statements is a statement: `else` is optional, and nothing reads its value. A `match` branch can be a single statement, without braces.

<!-- lucid context: const ERR_NOT_AUTHORIZED = err(403); state bonus: uint = 0; private fn pay(amount: uint): Result<uint, uint> { require(amount < 1_000_000, err(1)); return ok(amount); } -->
```lucid
public fn settle(sats: uint, ustx: uint, manager: principal?): Result<bool, uint> {
    match manager {
        some(m) => require(contract.caller == m, ERR_NOT_AUTHORIZED),
        none => {},
    }
    if sats > 0 {
        pay(sats)?;
    }
    if ustx > 100 {
        bonus += 1;
    }
    return ok(true);
}
```

```clarity
(define-public (settle (sats uint) (ustx uint) (manager (optional principal)))
  (begin
    (match manager m (asserts! (is-eq contract-caller m) ERR_NOT_AUTHORIZED) true)
    (if (> sats u0)
      (try! (pay sats))
      u0)
    (if (> ustx u100)
      (var-set bonus (+ (var-get bonus) u1))
      true)
    (ok true)))
```

The two branches of a Clarity `if` have one type, so the branch the source leaves out gets a constant of the type of the other: `true` after an assignment, `u0` after `pay(sats)?`, which is a `uint`. Its value is never read.

Branches that end with a value and branches of statements cannot be mixed. A `match` whose branches are values, used as a statement, is followed by `;`, as the memo of a transfer is in [`match`](types.md#match).

## `if let`

`if let some(v) = x` runs its block with the value inside an optional, and `if let ok(v) = r` or `if let err(e) = r` with one side of a response. The binding exists only in that block; `else`, `else if` and `else if let` follow, as for `if`.

<!-- lucid context: state count: uint = 0; const DEFAULT_PRICE = 100; map quotes: Map<uint, uint>; public fn quote(id: uint, p: uint): Result<bool, uint> { quotes[id] = p; return ok(true); } -->
```lucid
public fn record(memo: Buff<34>?): Result<bool, uint> {
    if let some(text) = memo {
        print(text);
    } else {
        count += 1;
    }
    return ok(true);
}

readonly fn price_of(id: uint): uint {
    return if let some(p) = quotes[id] { p * 2 } else { DEFAULT_PRICE };
}
```

```clarity
(define-public (record (memo (optional (buff 34))))
  (begin
    (match memo
      text
      (begin
        (print text)
        true)
      (var-set count (+ (var-get count) u1)))
    (ok true)))

(define-read-only (price-of (id uint))
  (match (map-get? quotes id) p (* p u2) DEFAULT_PRICE))
```

Used as a value, `if let` needs its `else`. There is no `if let none = x`: write `if x.is_none() { … }`.

## Where `return` can end a block

`return e;` always leaves the function. It can end the body, a branch whose value is the result of the function, or a branch of statements; it cannot end a block whose value is read, by a `let`, an argument or an operand, since Clarity has no value that leaves:

<!-- lucid program Vault.luc
contract Vault {
    public fn f(c: bool): Result<uint, uint> {
        let y = if c { return err(1); } else { 2 };
        return ok(y);
    }
}
-->
```text
Vault.luc:3:24: error: return ends a block whose value is read (here: the value of `y`): Clarity has no value `never`: exit before with a guard `if c { return e; }` or write `x ?? return e`
 3 |         let y = if c { return err(1); } else { 2 };
   |                        ^^^^^^
```

`x ?? return e` is the exit that stands in the middle of an expression. A statement whose branches all end with `return` ends its block: nothing may follow it, and it can end the body of a function, which then has no final value.

```lucid
public fn classify(o: uint?): Result<uint, uint> {
    match o {
        some(v) => {
            if v > 10 {
                return err(v);
            }
            return ok(v);
        },
        none => {
            return ok(0);
        },
    }
}
```

```clarity
(define-public (classify (o (optional uint)))
  (match o
    v
    (begin
      (asserts! (not (> v u10)) (err v))
      (ok v))
    (ok u0)))
```

## Guards in `as contract`

The body of `as contract` and of `restrict assets` is a block whose value is read: `return` cannot end it, but a guard, `require`, `x?` and `x ?? return e` leave the function from it.

<!-- lucid context: const ERR_ZERO = err(1); -->
```lucid
public fn pay(amount: uint, to: principal): Result<bool, uint> {
    return as contract with stx(amount) {
        if amount == 0 {
            return ERR_ZERO;
        }
        stx.transfer(amount, contract.self, to)?
    };
}
```

```clarity
(define-public (pay (amount uint) (to principal))
  (as-contract? ((with-stx amount))
    (asserts! (not (is-eq amount u0)) ERR_ZERO)
    (try! (stx-transfer? amount current-contract to))))
```

An exit from the body follows the rule of the allowances: if one is already exceeded when the body exits, Clarity undoes the body, drops the exit, and the block gives `err(i)` ([The value of the block](assets.md#the-value-of-the-block)).

## Exits in `init`

In [`init`](contracts.md#code-run-at-deployment), the code that the contract runs at deployment, an exit stops the deployment: `require(c, e)` is an `asserts!`, `x?` a `try!`, `x ?? return e` an `unwrap!`, and `x!` an `unwrap-panic`, at the top level of the contract. When one leaves, the contract is not created, nothing that `init` did remains, and its value, which any type may have, is only the error of the transaction. A guard cannot be written with `return`, which has nowhere to go:

<!-- lucid program Launch.luc
contract Launch {
    state open: bool = false;

    init {
        if block.height > 1_000_000 {
            return err(1);
        }
        open = true;
    }
}
-->
```text
Launch.luc:6:13: error: `init` has no result, and `return` cannot leave it: to stop the deployment, `require(c, e);` or `x?` (the contract is then not created)
 6 |             return err(1);
   |             ^^^^^^
```

`require(block.height <= 1_000_000, err(1));` says it.

`lucidc` checks a contract by having Clarinet deploy it, in a chain of its own, so `init` runs there, deployed by the first account of Clarinet's devnet. An exit there stops the check, and the error stands at `init`, with the deployer and the value of the exit:

<!-- lucid program Owned.luc
contract Owned {
    const OWNER = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5;
    state open: bool = false;

    init {
        require(tx.sender == OWNER, err(401u));
        open = true;
    }

    readonly fn is_open(): bool {
        return open;
    }
}
-->
```text
Owned.luc:5:5: error: the deployment stops in the chain of the check: `init`, run by ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM, exits with err(401u)
 5 |     init {
   |     ^^^^
```

## Depth of the produced Clarity

A guard with statements in the body of a function puts the rest of the function in a branch, so a long series of them nests the Clarity deeply; so do statements nested in the blocks of other statements. Clarity bounds the depth, and the compiler measures the Clarity it produces, function by function:

- A Stacks node and `clarinet check` refuse an expression nested deeper than 132 lists. The compiler refuses it too, where the first list goes too deep: move part of the function into a private function.
- The simnet of Clarinet, where the tests of a project run, cannot deploy a function nested deeper than about 40 lists (41 around a number, 39 around a string). For guards, the compiler switches to a flat form of the same behaviour, `(asserts! (not c) (begin … e))`; for nesting written in the source, it warns ([`deep-nesting`](warnings.md#deep-nesting)).
- At run time, a call fails beyond 128 nested applications on the path that runs, the callers included. The compiler does not check this limit.
