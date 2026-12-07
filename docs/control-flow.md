# Control flow: the three-position rule

Step 11c of v0.11; `return`, guards and `if` without `else` date from v0.8. `return e;` always means "leave the enclosing function with `e`". Where it can be written depends on a single rule: the position of the block it ends.

Migrating from v0.10: see [Migration notes](migration.md#control-flow).

| Block position | The block | `return e;` at its end |
|---|---|---|
| Terminal | Its value is the result of the function: the body, a branch of an `if` or a `match` that is itself terminal, the block of a guard | Accepted: the value of the block is `e` |
| Statement | Its value is ignored: a branch of an `if`, an `if let` or a `match` used as a statement | Accepted: `(asserts! false e)` leaves the function |
| Value | Its value is read: by a `let`, an assignment, an argument, an operand, a condition, the body of `as contract` | Refused |

Any statement can be written in any block, whatever its position: `let`, assignment, `require`, guard, and `if`, `if let` and `match` used as statements. Only the `return` that ends a value block is refused, at the position of the keyword, with what reads the value:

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

This limit comes from Clarity, checked with Clarinet 4.2.0: the branches of an `if` or a `match` must have the same type, and no form leaves the function while having the type of the other branch. `(if c (asserts! false u1) u2)` is refused (a `bool` and a `uint`), and so are `(unwrap! none u1)` and `(try! (err u1))` (undetermined type). `asserts!`, `unwrap!` and `try!` leave the function through `let`, `begin`, `if` and `match`, at any depth, but not through a call; only `asserts!` is lazy, so it is the only form that can exit after statements. Hence the three positions: at the end of a terminal block, the returned value is that of the block; at the end of a statement block, `(asserts! false e)` exits and its value, `true`, is ignored; at the end of a value block, a value `never` would be needed, and it does not exist. `x ?? return e` remains the only exit allowed in the middle of an expression.

<!-- lucid context: state count: uint = 0; state log: uint = 0; -->
```lucid
public fn deposit(amount: uint): Result<uint, uint> {
    if amount == 0 { return err(1); }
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

The value left by a guard can be `ok(…)`, `err(…)` or, in a function that does not return a response, an ordinary value. In a public function, the VM keeps the writes made before an `ok` exit and rolls back those made before an `err` exit. A guard placed in a private function leaves only that function.

## Value or statement: the shape of the branches decides

`if`, `if let` and `match` have two uses, decided by the way their branches end:

| Use | Each branch | `else` | After |
|---|---|---|---|
| Value | ends with a value, or with `return` if the construct is terminal | Required | An expression: `;` to ignore it as a statement |
| Statement | is a block of statements, or ends with `return` | Optional | `;` optional |

A branch that ends with `return` suits both uses; mixing a value branch and a statement branch is refused: `` inconsistent branches: used as a value, each branch ends with a value; used as a statement, each branch is a block of statements terminated by `;` or ends with return ``. A chain has at most 64 conditions.

In a `match` used as a statement, a branch can be a single statement, without braces: `require(c, e)`, `x = v`, `x += v`, `m[k] = v`, `return e`, or an expression whose value is ignored. A `require` branch or an assignment gives the statement alone, without the `true` that closes a block of statements: this is the form of the original of `zonefile-resolver`.

```lucid fragment
match namespace_props.namespace_manager {
    some(manager) => require(contract.caller == manager, ERR_NOT_AUTHORIZED),
    none => require(contract.caller == name_owner, ERR_NOT_AUTHORIZED),
}
```

```clarity
(match (get namespace-manager namespace-props) manager (asserts! (is-eq contract-caller manager) ERR_NOT_AUTHORIZED) (asserts! (is-eq contract-caller name-owner) ERR_NOT_AUTHORIZED))
```

A branch that is a value may be a tuple, written without parentheses since v0.14: after `=>`, `{` followed by a name and `:`, or by `...`, starts a tuple, and any other brace a block. No statement starts with `name:` or `...`, so the two tokens after the brace decide. A tuple as the only content of a block keeps its own braces, `if c { { ...found, index: i } } else { found }`; where a block is required (an `if` branch, a function body), a brace followed by `name:` is refused with that form: `` a block opens here, not a tuple: `sats:` starts no statement. A tuple that is the value of the block is written inside it, `{ { sats: … } }`; a binding is written `let sats = …;` ``.

```lucid
readonly fn position(stake: uint?): { sats: uint, ustx: uint } {
    return match stake {
        some(sats) => { sats: sats, ustx: sats * 5 },
        none => { sats: 0, ustx: 0 },
    };
}
```

```clarity
(define-read-only (position (stake (optional uint)))
  (match stake sats { sats: sats, ustx: (* sats u5) } { sats: u0, ustx: u0 }))
```

A `match` whose branches are values keeps its meaning: used as a statement, it is followed by `;`, like the memo handling of [ClarityCoin.luc](../examples/ClarityCoin.luc), which gives `(match memo to-print (print to-print) 0x)`. Without `;`, the message says so: `` expected `;` after this match used as a statement: its branches end with values, which the statement ignores. Write `;` after `}`, or branches of statements `{ …; }` ``.

## `if let`: an optional or a response, and its else

`if let some(v) = x`, `if let ok(v) = r` and `if let err(e) = r` open the value, evaluated once; the binding exists only in the first block. `else`, `else if` and `else if let` follow, as for `if`. For `ok` and `err`, the other side of the response receives a fresh binder (`lucid-err-N`, `lucid-ok-N`) that the source does not write.

```lucid fragment
if let some(message) = memo {
    print(message);
} else if let ok(code) = status {
    print(code);
} else {
    print(0);
}
let price = if let some(p) = quotes[id] { p } else { DEFAULT_PRICE };
```

```clarity
(match memo message (begin (print message) true) (match status code (begin (print code) true) lucid-err-0 (begin (print 0) true)))
(let ((price (match (map-get? quotes id) p p DEFAULT_PRICE))) …)
```

Used as a value, `if let` requires an `else`: `` expected `else`: an if let used as a value gives a value in each case, else included. To act only when the value is present, end its statements with `;` ``. Patterns are written in lowercase (`if let Some(v)` is refused with `if let some(v)`), and `if let none = x` does not exist: `if x.is_none() { … }`.

## A statement whose branches all return

A statement whose branches all end with `return` ends its block: nothing runs after it, and a statement that would follow it is refused (`unreachable statement: all the preceding branches end with return`). It can therefore end the body of a function, which then has no final value:

```lucid
public fn classify(o: uint?): Result<uint, uint> {
    match o {
        some(v) => {
            if v > 10 { return err(v); }
            return ok(v);
        },
        none => { return ok(0); },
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

## What the compiler produces

The Clarity is the one you would write by hand; a program accepted before step 11c keeps its own byte for byte.

| Lucid form | Position | Generated Clarity form |
|---|---|---|
| `if c { return e; }` | Everywhere | `(asserts! (not c) e)`. For `!c` and `a != b`, the emitted condition is `c` and `(is-eq a b)`. |
| `if c { A; return e; }` followed by `rest` | Terminal | `(if c (begin A e) rest)`: the rest becomes the `else` branch; flat beyond the [depth](#depth-of-the-produced-clarity) that the simnet deploys |
| same | Elsewhere | `(asserts! (not c) (begin A e))`, then the rest |
| `if c { A; return e; } else { B; }` | Elsewhere | `(asserts! (not c) (begin A e))`, then `B` |
| `if let some(v) = o { A; return e; }` followed by `rest` | Terminal | `(match o v (begin A e) rest)` (S1: the rest becomes the `none` branch); S2 beyond the depth that the simnet deploys |
| same | Elsewhere | `(match o v (begin A (asserts! false e)) true)` (S2) |
| `if let … { A } else { B }` as a statement | Everywhere | `(match o v (begin A true) (begin B true))`; for `ok(v)`, `(match r v (begin A true) lucid-err-N (begin B true))` |
| Statement block of one `require`, guard or assignment, or a body or terminal branch of one of them followed by `return true;` | Everywhere | That form alone, without `begin` or `true` (since v0.13): `if let some(c) = o { require(d, e); }` gives `(match o c (asserts! d e) true)`, `if c { x = 1; }` gives `(if c (var-set x u1) true)`, the body `{ x = a; return true; }` gives `(var-set x a)`. An `asserts!`, a `var-set` and a `map-set` are `true` whenever they return; any other form, or several, keeps `(begin … true)` |
| Statement branch that ends with `return e` | Outside S1 | `(asserts! false e)` in place of the final `true` |
| Branch `=> require(c, e)` | Everywhere | `(asserts! c e)` |
| Statement `if c { i; }` | Everywhere | `(if c (begin i true) true)` |
| Statement `if c { x?; }`, the other branch missing or empty | Everywhere | `(if c (try! x) k)` (since v0.14), `k` the constant of the type of `x?`: `true`, `u0`, `0` or `none`; `if c { } else { x?; }` gives `(if c k (try! x))`. Another type of `x?` (a principal, a sequence, a tuple, a type left to Clarinet), more than `x?;` in the branch, two branches with statements, an `else if`, `if let` and `match` keep `(begin (try! x) true)` |
| Statement `if c { i; } else if d { j; } else { k; }` | Everywhere | `(if c (begin i true) (if d (begin j true) (begin k true)))` |
| Value `if c { a } else if d { b } else { e }` | Everywhere | `(if c a (if d b e))` |

S1 applies only in terminal position, when a single branch continues and it binds no name of the source, and while the function stays within the [depth](#depth-of-the-produced-clarity) that the simnet deploys: Clarity forbids shadowing a name, and the rest, placed in the branch, could no longer bind the same one. A branch that binds `_` or the fresh binder of an `if let ok(v)` receives the rest (`if let ok(v) = r { return ok(v); }` gives `(match r v (ok v) lucid-err-N rest)`). Elsewhere, a chain whose first branch returns flattens into successive `asserts!`, and the other forms take S2.

A statement `if` whose one branch is `x?;` alone is written as hand-written Clarity writes it, the `try!` as the branch and, as the other branch, a constant of the same type, since Clarity requires the two branches of an `if` to have one type: `true` for a `bool`, `u0` for a `uint`, `0` for an `int`, `none` for an optional. The value of the statement is never read, so the constant changes nothing; Lucid refuses `x?;` whose value is a response (`ignored response`), as Clarity refuses a response left in the middle of a block. Before v0.14, the branch was `(begin (try! x) true)` and the other `true`:

```lucid
private fn pay(amount: uint): Result<uint, uint> {
    require(amount < 1_000_000, err(1));
    return ok(amount);
}
public fn settle(sats: uint, ustx: uint): Result<bool, uint> {
    if sats > 0 {
        pay(sats)?;
    }
    if ustx > 0 {
        stx.transfer(ustx, tx.sender, contract.self)?;
    }
    return ok(true);
}
```

```clarity
(define-public (settle (sats uint) (ustx uint))
  (begin
    (if (> sats u0)
      (try! (pay sats))
      u0)
    (if (> ustx u0)
      (try! (stx-transfer? ustx tx-sender current-contract))
      true)
    (ok true)))
```

The type is the one the type checker knows: a call of a Clarity dependency given without its interface keeps the general form, as does an `if let`, a `match` or an `else if`; a contract that Clarinet provides, such as the sBTC token, is known to the compiler since v0.15 ([The contracts that Clarinet provides](contracts.md#the-contracts-that-clarinet-provides)).

## Depth of the produced Clarity

S1 and the terminal guard `if c { A; return e; }` place the rest of the function in a branch, so a long sequence of such guards nests the produced Clarity as deeply; so does a statement nested in the blocks of other statements. A guard without statements, `if c { return e; }`, and a chain of guards stay flat. Three limits apply, measured with Clarinet 4.2.0 and read in stacks-core 4.1.0 (step 12c of v0.12):

| Limit | Where it applies | Lists, the `define` at 1 |
|---|---|---|
| Publication | A Stacks node and `clarinet check` refuse an expression nested deeper (`AST has too deep of an expression nesting`), counted twice. The checker counts a tuple `{ … }` one level and refuses from 133: `MAX_CALL_STACK_DEPTH` (128) plus `AST_CALL_STACK_DEPTH_BUFFER` (5). The parser counts a tuple `{ … }` two levels, the list of pairs it becomes, and refuses beyond 134 | 132; 134 for the parser, a tuple `{ … }` counting two |
| Execution | A call fails (`MaxStackDepthReached`) beyond 127 nested applications on the path that runs, the frames of the callers included | 128 on the path that runs, for a function called by a transaction |
| Simnet of Clarinet (clarinet-sdk) | Its WebAssembly build reads each function body back as JSON, with the recursion limit of `serde_json`: it does not deploy the contract (`Failed to deserialize vm.Value`). The native build lifts the limit; a node never meets it | 41 around a name, a number, a bool or `none`; 40 around a buffer or a standard principal; 39 around a string or a contract principal |

The compiler measures the Clarity it produces, function by function:

- **S1 gives way to the flat form.** When S1 would nest a function beyond what the simnet deploys, the function is lowered without it: each terminal guard with statements becomes `(asserts! (not c) (begin A e))` and each terminal `if let` the form S2, as everywhere else, with the same behaviour. Nineteen guards with statements nest 42 lists with S1, 5 flat; eighteen keep S1, at 40. Below the limit, the Clarity does not change: the corpus and the examples nest at most 12 lists.
- **Nesting written in the source** is reported where the first list goes too deep: by the warning [`deep-nesting`](warnings.md) beyond the simnet limit, which only the simnet has, and by an error beyond 132, which a node refuses (`` the Clarity produced nests 133 lists deep here, and Clarity refuses an expression nested deeper than 132 (`AST has too deep of an expression nesting`): move part of it into a private function ``), or beyond 134 as the parser counts, for example in a `clarity` block that nests tuples `{ … }` (`` the Clarity produced nests 136 lists deep here, a tuple `{ … }` counting as two lists, and Clarity refuses an expression nested deeper than 134 … ``). The execution limit depends on the path that runs and on the callers: it is not checked.
- **Tuples.** Since v0.13 the compiler writes a tuple with braces, `{ a: x, b: y }`, which the parser of Clarity expands into `(tuple (a x) (b y))`: one level for the checker, two for the parser. A tuple at the deepest point of a function, inside 131 or 132 lists, is therefore published, where v0.12 refused the 133rd or 134th list of `(tuple (a x))`; both counts are applied, so nothing that Clarity refuses is accepted. For the simnet and its warning, a tuple remains two lists, as the simnet stores it expanded.

The suite `tests/depth.mjs` checks the two lowerings in simnet, the warning against the simnet verdict around five kinds of values (a number, a string, a buffer, a standard principal, a contract principal), and both publication limits against `clarinet check`, a tuple `{ … }` of a `clarity` block on each side of each.

## Guards in the body of `as contract`

The body of `as contract` and of `restrict assets` is a block whose value is read (it becomes `ok(v)`): `return` cannot end it, but a guard, `require`, `x?` and `x ?? return e` leave the function from it, as everywhere. Any exit from the body follows the rule of the exceeded allocation (see [The value of the block](assets.md#the-value-of-the-block)): if an allocation is already exceeded at the moment of exiting, Clarity rolls back the body, abandons the exit, and the block evaluates to `err(i)`.

<!-- lucid context: const ERR_ZERO = err(1); -->
```lucid
public fn pay(amount: uint, to: principal): Result<bool, uint> {
    return as contract with stx(amount) {
        if amount == 0 { return ERR_ZERO; }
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
