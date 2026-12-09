# Reporting errors

A function reports an error by returning `err(…)`. The error is a value, declared once as a constant, and `require`, `?? return` and `?` leave the function with it.

## Error constants

An error constant holds the whole error value, `err(…)`, as in Clarity. `require(c, e)` leaves the function with `e` when `c` is false; `e` is evaluated only then.

```lucid
contract Vault {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100);

    state paused: bool = false;

    public fn pause(): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        paused = true;
        return ok(true);
    }

    readonly fn is_paused(): bool {
        return paused;
    }
}
```

```clarity
(define-constant ERR_OWNER_ONLY (err u100))

(define-public (pause)
  (begin
    (asserts! (is-eq contract-caller OWNER) ERR_OWNER_ONLY)
    (var-set paused true)
    (ok true)))
```

A one-off error is written in place, `require(c, err(5))`. The guard `if c { return e; }` is the same exit as `require(!c, e)` ([Guards](control-flow.md#guards)). A constant declared as a plain number is not an error value, and the compiler says so:

<!-- lucid program Vault.luc
contract Vault {
    const OWNER = tx.sender;
    const OWNER_ONLY = 100u;

    state paused: bool = false;
    public fn pause(): Result<bool, uint> {
        paused = true;
        return ok(true);
    }
    public fn resume(): Result<bool, uint> {
        require(contract.caller == OWNER, OWNER_ONLY);
        paused = false;
        return ok(true);
    }
}
-->
```text
Vault.luc:11:43: error: the function returns a Result: the exit value must be a response, but constant `OWNER_ONLY` is a plain value, of type uint. Write `err(…)` or declare the constant as an error value, for example `const E = err(100u);`
 11 |         require(contract.caller == OWNER, OWNER_ONLY);
    |                                           ^^^^^^^^^^
```

## Leaving when a value is absent

`x ?? return e` gives the value inside `x`, an optional or a response, or leaves the function with `e` when `x` is `none` or an `err`. It stands wherever an expression does.

<!-- lucid context: const ERR_NO_ACCOUNT = err(101); const ERR_INSUFFICIENT = err(102); map balances: Map<principal, uint>; public fn deposit(amount: uint): Result<bool, uint> { balances[tx.sender] = (balances[tx.sender] ?? 0) + amount; return ok(true); } -->
```lucid
public fn withdraw(amount: uint): Result<uint, uint> {
    let balance = balances[tx.sender] ?? return ERR_NO_ACCOUNT;
    require(balance >= amount, ERR_INSUFFICIENT);
    balances[tx.sender] = balance - amount;
    return ok(balance - amount);
}
```

```clarity
(define-public (withdraw (amount uint))
  (let ((balance (unwrap! (map-get? balances tx-sender) ERR_NO_ACCOUNT)))
    (asserts! (>= balance amount) ERR_INSUFFICIENT)
    (map-set balances tx-sender (- balance amount))
    (ok (- balance amount))))
```

On a response, `?? return e` drops the error that `x` carries and leaves with `e`; to keep that error, write `x?`. The exit value runs to the end of the expression: `a ?? return b + 1` leaves with `b + 1`, and adding to the value takes parentheses, `(a ?? return b) + 1`.

The exit value is evaluated only when the function leaves. `unwrap!` would evaluate it every time, so when it is a call or a computation, the Clarity tests `x` with `asserts!` first, then reads the value with an `unwrap-panic` that cannot fail:

<!-- lucid context: private fn refuse(code: uint): Result<uint, uint> { print(code); return err(code); } -->
```lucid
public fn take(o: uint?): Result<uint, uint> {
    let v = o ?? return refuse(7);
    return ok(v);
}
```

```clarity
(define-public (take (o (optional uint)))
  (let ((v (let ((lucid-x-0 o))
          (asserts! (is-some lucid-x-0) (refuse u7))
          (unwrap-panic lucid-x-0))))
    (ok v)))
```

## Passing an error on

`x?` gives the value inside `x`, or leaves the function with what `x` holds instead: its error, unchanged, or `none`. It is Clarity's `try!`.

<!-- lucid context: map balances: Map<principal, uint>; -->
```lucid
public fn deposit(amount: uint): Result<bool, uint> {
    stx.transfer(amount, tx.sender, contract.self)?;
    balances[tx.sender] = (balances[tx.sender] ?? 0) + amount;
    return ok(true);
}
```

```clarity
(define-public (deposit (amount uint))
  (begin
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set balances tx-sender (+ (default-to u0 (map-get? balances tx-sender)) amount))
    (ok true)))
```

In a function that returns a `Result`, `?` on an optional would leave with `none`, which is not a response: the compiler refuses it and asks for `?? return err(…)`.

A value nested twice, such as a response that holds another one, takes `?` twice, written `(x?)?`. Written together, `x??` is the default operator `??` of the next section, and with no default value after it the compiler says so and gives `(x?)?`.

## A default value

`x ?? d` gives the value inside `x`, or `d` when `x` is absent, and the function goes on. `d` is evaluated only for `none`.

<!-- lucid context: const SELLER = tx.sender; map fees: Map<uint, uint>; public fn set_fee(id: uint, fee: uint): Result<bool, uint> { require(contract.caller == SELLER, err(100)); fees[id] = fee; return ok(true); } private fn standard_fee(): uint { return 25; } -->
```lucid
readonly fn fee_of(id: uint): uint {
    return fees[id] ?? 0;
}

readonly fn fee_or_standard(id: uint): uint {
    return fees[id] ?? standard_fee();
}
```

```clarity
(define-read-only (fee-of (id uint))
  (default-to u0 (map-get? fees id)))

(define-read-only (fee-or-standard (id uint))
  (match (map-get? fees id) lucid-opt-0 lucid-opt-0 (standard-fee)))
```

`default-to` evaluates its default even when the value is there, so a default that is a call or a computation gives a `match` instead.

## Forcing a value

`x!` gives the value inside `x`, and aborts the transaction when `x` is `none` or an `err`. An abort is not an exit: no error code reaches the caller, every write of the transaction is undone, and a contract that called this one cannot catch it. The compiler warns:

<!-- lucid program Registry.luc
contract Registry {
    map owners: Map<uint, principal>;

    public fn claim(id: uint): Result<bool, uint> {
        owners[id] = tx.sender;
        return ok(true);
    }

    readonly fn owner_of(id: uint): principal {
        return owners[id]!;
    }
}
-->
```text
Registry.luc:10:16: warning[unwrap-panic]: `!` aborts the transaction without an error code if the value is none or err(…): the caller will not know why. Prefer `?? return err(…)`, `?` or `match`; if the failure is impossible, say so with `@allow(unwrap-panic)`
 10 |         return owners[id]!;
    |                ^^^^^^^^^^^
```

`!=` is read first: `x!=y` is the comparison `x != y`. To compare the forced value, write `x! == y`.

## What an exit undoes

A public function that leaves with `err` undoes every write of the call and drops its events; one that leaves with `ok` keeps them. A private function only leaves itself: its writes stand, and its caller receives the value. Passing the error on with `?` makes the public function leave with `err` too, which undoes them.

<!-- lucid context: const ERR_NO_ACCOUNT = err(101); const ERR_INSUFFICIENT = err(102); map balances: Map<principal, uint>; public fn deposit(amount: uint): Result<bool, uint> { balances[tx.sender] = (balances[tx.sender] ?? 0) + amount; return ok(true); } -->
```lucid
private fn debit(who: principal, amount: uint): Result<uint, uint> {
    let balance = balances[who] ?? return ERR_NO_ACCOUNT;
    require(balance >= amount, ERR_INSUFFICIENT);
    balances[who] = balance - amount;
    return ok(balance - amount);
}

public fn pay(to: principal, amount: uint): Result<bool, uint> {
    debit(tx.sender, amount)?;
    balances[to] = (balances[to] ?? 0) + amount;
    return ok(true);
}
```

```clarity
(define-public (pay (to principal) (amount uint))
  (begin
    (try! (debit tx-sender amount))
    (map-set balances to (+ (default-to u0 (map-get? balances to)) amount))
    (ok true)))
```

An exit value need not be an error. `x ?? return ok(0)` leaves with success and keeps the writes, and in a function that does not return a `Result`, the exit value is a value of its return type: `let v = m[k] ?? return 0;`.
