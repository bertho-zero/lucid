# Reporting errors: error constants, `require` and `?? return`

One rule, the Clarity idiom: an error constant is an **error value**, declared with `err(…)`. The forms that exit the function receive this value and return it unchanged.

```lucid
contract Vault {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100u);
    const ERR_UNKNOWN_ACCOUNT = err(101u);
    const ERR_INSUFFICIENT = err(102u);

    map balances: Map<principal, uint>;

    public fn withdraw(who: principal, amount: uint): Result<uint, uint> {
        require(tx.sender == OWNER, ERR_OWNER_ONLY);
        let balance = balances[who] ?? return ERR_UNKNOWN_ACCOUNT;
        require(balance >= amount, ERR_INSUFFICIENT);
        balances[who] = balance - amount;
        return ok(balance - amount);
    }

    readonly fn balance_of(who: principal): uint {
        return balances[who] ?? 0u;
    }
}
```

```clarity
(define-constant ERR_OWNER_ONLY (err u100))
(define-constant ERR_UNKNOWN_ACCOUNT (err u101))
(define-constant ERR_INSUFFICIENT (err u102))

(define-public (withdraw (who principal) (amount uint))
  (begin
    (asserts! (is-eq tx-sender OWNER) ERR_OWNER_ONLY)
    (let ((balance (unwrap! (map-get? balances who) ERR_UNKNOWN_ACCOUNT)))
      (asserts! (>= balance amount) ERR_INSUFFICIENT)
      (map-set balances who (- balance amount))
      (ok (- balance amount)))))

(define-read-only (balance-of (who principal))
  (default-to u0 (map-get? balances who)))
```

| Lucid form | Generated Clarity | Effect |
|---|---|---|
| `require(c, e);` | `(asserts! c e)` | If `c` is false, the function returns `e`. `e` is evaluated only in that case. |
| `x ?? return e` | `(unwrap! x e)` if `e` is inert, otherwise `(let ((lucid-x-0 x)) (asserts! (is-some lucid-x-0) e) (unwrap-panic lucid-x-0))`, `is-ok` for a `Result` | If `x` is `none` or an `err(…)`, the function returns `e`. `e` is evaluated only in that case. Otherwise the expression is the content of `some(…)` or `ok(…)`. |
| `x ?? d` | `(default-to d x)` if `d` is inert, otherwise `(match x v v d)` | Fallback value, and the function continues. `default-to` evaluates `d` even for `some`, so it takes only a `d` without effect (since v0.13, the rule of `?? return` below); any other `d` is evaluated only for `none`. |
| `x?` | `(try! x)` | Propagates the error of `x` (or `none`) without replacing it. |
| `if c { return e; }` | `(asserts! (not c) e)` | Guard: same exit as `require(!c, e)`. |

`e` is the value returned by the function: `require(c, ERR_OWNER_ONLY)`, `require(c, err(5u))` or, more rarely, an exit that is not an error, such as `x ?? return ok(0u)`. In a function that does not return a `Result`, `e` is an ordinary value of the return type, for example `let v = m[k] ?? return 0u;`. With `x ?? return e` applied to a `Result`, the error carried by `x` is dropped in favour of `e`. To propagate it, write `x?`.

`x ?? return e` is accepted wherever an expression is: in a `let`, an argument, an operand, an assignment, the block of an `if let`. This is possible because `unwrap!` and `asserts!` exit the function from any position in Clarity, like `try!`. `??` remains the operator with the lowest precedence and `e` extends to the end of the expression: `a ?? return b + 1u` returns `b + 1u`, and `(a ?? return b) + 1u` needs parentheses. The form is refused outside a function, in the initialisation of a constant for example.

**Exit value evaluated only on exit (v0.10.1 fix).** `unwrap!` is a native function of Clarity: the VM evaluates both its arguments before the call. The compiler therefore passes it only an inert exit value, whose evaluation can neither write, emit an event, call a function, exit the function nor fail: literal, constant, parameter, binding, read of a `state` variable or of a map, keyword such as `tx.sender`, and `ok(…)`, `err(…)`, `some(…)`, tuple, list, comparison or `a ?? b` of inert values. This is the case for every exit of the examples and of the corpus, whose Clarity is unchanged. Any other exit value (function call, arithmetic, which can overflow, `x!`, `?`, `if`…) is evaluated behind `asserts!`, a special form:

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

Up to v0.10.0, this code gave `(unwrap! o (refuse u7))`: `refuse` was called even when `o` held a value, and its writes remained if the function then returned `ok`. The generated `unwrap-panic` cannot fail, since `asserts!` has already exited the function for `none` or `err(…)`, and it does not trigger the warning of the same name, which is about `x!` in the source. The choice of `is-some` or `is-ok` follows the type of `x`; when the type checker does not know it (result of a function of a Clarity dependency or of a `clarity` block), an exit value that is not inert is refused, and the message suggests a constant or a terminal `match`.

In a public function, the VM rolls back the writes that precede an `err` exit and keeps those that precede an `ok` exit. In a private function, only that function is exited: the caller receives `e` and carries on.

**Migrating from v0.7.** `require(c, CODE)` used to wrap the code in `err`. This shortcut no longer exists: declare `const OWNER_ONLY = err(100u);` instead of `const OWNER_ONLY = 100u;`, keep `require(c, OWNER_ONLY)`, and replace `err(OWNER_ONLY)` with `OWNER_ONLY`. A one-off code is written `require(c, err(5u))`. Since v0.9, the compiler's type checker checks the type of `e` against the declared return type, before Clarinet and at the position of the value (see [Values and types](types.md)). The most common case, a plain value passed in a function that returns a `Result`, has its own message:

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

An exit value of another type is refused in the same way. A constant `err(true)` passed in a `Result<uint, uint>` function gives ``exit value: `f` is declared to return Result<uint, uint>, but this value is of type Result<_, bool>; the error must be of type uint, this one is of type bool``.

## Clarity Coin, identical to the Stacks Cookbook

[ClarityCoin.luc](../examples/ClarityCoin.luc) is now written like its reference:

<!-- lucid context: const ERR_NOT_TOKEN_OWNER = err(4); fungible clarity_coin: Token; public fn mint(amount: uint): Result<bool, uint> { return clarity_coin.mint(amount, tx.sender); } -->
```lucid
public fn transfer(amount: uint, sender: principal, recipient: principal, memo: Buff<34>?): Result<bool, uint> {
    require(tx.sender == sender || contract.caller == sender, ERR_NOT_TOKEN_OWNER);
    clarity_coin.transfer(amount, sender, recipient)?;
    match memo {
        some(to_print) => print(to_print),
        none => 0x,
    };
    return ok(true);
}
```

The produced Clarity has the same AST as [clarity-coin.clar](../examples/standards/clarity-coin.clar), the Cookbook contract, up to comments and layout. The test suite checks it, without any normalization: the token `clarity_coin` is published as `clarity-coin`, the functions `get_balance`… as `get-balance`…, and the binder `to_print` becomes `to-print`, as in the reference. The constants `ERR_OWNER_ONLY`, `TOKEN_NAME`… keep their names, which are also those of the Cookbook.
