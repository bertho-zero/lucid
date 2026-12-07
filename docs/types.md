# Values and types

This page covers pattern matching and token operations, type aliases, the type checker, the typing of integer literals, read-only functions and what is left to Clarinet.

## Pattern matching, propagation and token operations

This syntax was introduced in v0.2. Memo handling in the `transfer` function of [ClarityCoin.luc](../examples/ClarityCoin.luc):

```lucid fragment
clarity_coin.transfer(amount, sender, recipient)?;
match memo {
    some(to_print) => print(to_print),
    none => 0x,
};
return ok(true);
```

The `?` suffix propagates the error of the transfer before the memo is handled. If the transfer succeeds, `none` produces no log event. With `some(0x)`, the VM emits a `print` event whose value is an empty buffer. `print(x)` also returns the value of `x`.

| Lucid expression | Generated Clarity form |
|---|---|
| `ft.transfer(amount, sender, recipient)` | `(ft-transfer? ft amount sender recipient)` |
| `ft.total_supply()` | `(ft-get-supply ft)` |
| `nft.mint(id, recipient)` | `(nft-mint? nft id recipient)` |
| `nft.owner_of(id)` | `(nft-get-owner? nft id)` |
| `nft.transfer(id, sender, recipient)` | `(nft-transfer? nft id sender recipient)` |
| `ft.burn(amount, owner)`, `nft.burn(id, owner)` (v0.8) | `(ft-burn? ft amount owner)`, `(nft-burn? nft id owner)` |
| `print(value)` | `(print value)` |
| `match x { some(v) => a, none => b }` | `(match x v a b)` |
| `match x { ok(v) => a, err(e) => b }` | `(match x v a e b)` |

The type of the asset comes from its `fungible` or `nonfungible` declaration. A `match` accepts exactly two complementary patterns, in the order the author chooses. The VM evaluates the subject once, then the selected branch. Each binding belongs to its branch. After `=>`, a branch can hold an expression, or a block with statements and a final value; since step 11c of v0.11, in a `match` used as a statement, a block of statements or a single statement (`require(c, e)`, an assignment, `return e`): see [Control flow](control-flow.md). A trailing comma is allowed. To return a tuple literal directly after `=>`, put it in parentheses, for example `({ balance: amount })`.

## Type aliases

Since step 12e of v0.12, `type Name = T;` gives a type a name: a synonym, not a new type. It is declared at the top level of a file, in the body of a contract or in a file without `contract`, and its name is a type name, in PascalCase. It stands wherever a type does: a parameter, a result, a constant, a `state`, a map, a token, a field, an `interface`, a `let`, `from_consensus_buff<T>`, `clarity<T> { … }`, another alias or a struct. A bound repeated in several places (the `Buff<34>?` of a memo, the `Ascii<256>` of a URI, the list of signers) is written once; a struct is a tuple with named fields, an alias names any type, the tuple types `{ … }` included.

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

Nothing is emitted for an alias: each use is replaced by its type, as a struct is by its tuple, and the published interface shows the type in full.

```clarity
(define-map tips uint { sender: principal, amount: uint, memo: (optional (buff 34)) })

(define-data-var count uint u0)

(define-public (tip (amount uint) (memo (optional (buff 34))))
```

A file shares its aliases as it shares its structs, `import { Memo } from "./types/Tips.luc";`, by name or under another one with `as` ([Modules](contracts.md#modules-sharing-structs-and-constants)); an alias that holds a `Trait<I>` stays in its file, as a trait belongs to the contract that imports it. The diagnostics name the alias where the source writes it, then the type it stands for, exactly:

```lucid error
contract Tips {
    type Memo = Buff<34>?;

    readonly fn memo(): Memo {
        return some(0x0011223344556677889900112233445566778899001122334455667788990011223344);
    }
}
```

```text
Bad.luc:5:16: error: return type: `memo` is declared to return Memo (Buff<34>?), but this value is of type Buff<35>?
 5 |         return some(0x0011223344556677889900112233445566778899001122334455667788990011223344);
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

Refused, before Clarinet, at the name: an alias that contains itself, directly or through a struct or another alias (`` recursive type alias `Tree`: a type alias is replaced by its type, which cannot contain the alias, directly or through another type ``); an unknown type; a name already taken by a struct, another alias or a trait imported under an alias (`` duplicate type name `Entry`: the struct `Entry` (line 4) already has it; rename the type alias ``), and likewise a struct under the name of an alias or, since 0.12.0, of a trait imported under an alias (`` `Reader` is already the name of the imported trait `Reader` (line 4), which `Trait<Reader>` names; rename the struct ``); a name that is not in PascalCase or is a word of the language (`List`, `Result`…); an alias used as a value (`` `Fee` is a type alias (line 4), a type, not a value: it is written where a type is expected (`x: Fee`) ``). A public function declares a `Result`, which an alias may name: `type Answer = Result<uint, uint>;`. Generics are not part of the language: an alias has no parameter.

## Type checking

Since v0.9 the compiler checks types itself, before calling Clarinet. A type error is reported in one to two milliseconds, in the vocabulary of Lucid (`uint`, `Result<bool, uint>`, `T?`), at the position of the faulty expression, with the source line and the expression underlined. Clarinet is then not called. When the type checker has nothing to say, Clarinet validates the generated contract exactly as before: it remains the oracle.

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;
    fungible coin: Token;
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

The four errors of one contract are reported together. Before v0.9 they came from Clarinet, one per compilation: `expecting expression of type '(response uint uint)', found '(optional uint)'` at the start of the function, `expecting expression of type 'uint', found 'int'`, `detected two execution paths, returning two different expression types` and `intermediary responses in consecutive statements must be checked`.

The [concordance oracle](testing.md#concordance-oracle) checks, on every `npm test`, that the types the checker infers agree with the contract interface Clarinet reports.

### Integer literals: the `u` suffix is optional

Clarity distinguishes `1` (`int`) from `u1` (`uint`), and a contract handles almost only `uint` values. Since v0.9 the type checker knows the expected type at each position: an integer literal written without a suffix takes the type `uint` when its position requires one.

```lucid
contract Counter {
    const ERR_ZERO = err(100);          // (define-constant ERR_ZERO (err u100)): exits from a Result<…, uint> function
    const STEP = 5;                     // (define-constant STEP 5): only use, with an int
    state last_id: uint = 0;            // u0: the variable is declared uint
    state drift: int = 0;               // 0

    public fn bump(amount: uint): Result<uint, uint> {
        require(amount > 0, ERR_ZERO);  // (> amount u0)
        last_id += 1;                   // (+ (var-get last-id) u1)
        drift -= STEP;                  // (- (var-get drift) STEP)
        return ok(last_id * 2);         // (* (var-get last-id) u2)
    }
}
```

**The rule.** An integer literal without a suffix is an `int`, as in Clarity, unless the expected type at its position is `uint`: it is then a `uint`. The expected type comes from three sources, and from them only.

1. **A declaration.** The parameter of a called function (of the contract, of a trait, of another Lucid contract of the project or given with `--dep NAME=File.luc`, of a Clarity dependency, of the standard library, of a token), the type of a `state`, the annotation of a `const` or a `let`, the field of a `struct`, the key and the value of a map, the identifier of a token, its supply cap, the amount of an allocation (`stx(100)`), the return type of the function for its final value and for each early exit (`require(c, err(1))`, `x ?? return err(2)`, guard). Since v0.10 this includes the parameters of the function given to `map`, `filter` or `fold`, for the elements of a list literal and for the initial value (`[1, 2].map(double)`, `xs.fold(sum, 0)`), as well as the index of `xs[i]` and the bounds of `slice`. Since v0.11, the variable of a compound assignment (`total += 1`) and the field that a spread replaces (`{ ...entry, amount: 0 }`, the `amount` field of `entry`).
2. **The neighbour.** The other operand of `+ - * / %` and, since v0.14, of `& | ^ **`, of `< > <= >=`, of `== !=`, the optional value before `??`, the other elements of a list, the other branch of an `if` or a `match`: if one is a `uint`, the literals of the other are too. `amount > 0`, `[n, 1, 2]`, `balances[who] ?? 0`.
3. **The uses of a name.** A `let` or a `const` without annotation, bound to a literal, takes the type that its uses require. `const ERR_ZERO = err(100);` is a `Result<_, uint>` because it exits from a function that returns a `Result<…, uint>`; `let fee = 3;` is a `uint` if `fee` is added to a `uint`. If no use requires a `uint`, the name remains an `int`. A constant imported from another file (v0.12) is the exception: it is copied into each contract that imports it, and its type must not depend on the uses of each one. Its integer literals carry their type, a `u` suffix or the annotation of the constant; a literal without either is refused at the import ([Modules](contracts.md#modules-sharing-structs-and-constants)).

The expected type passes through what only carries a value: `ok(…)`, `err(…)`, `some(…)`, a list or tuple literal, a spread (since v0.11), the read `xs[i]` of a list (`const PRIMES = [2, 3, 5];` then `n + (PRIMES[i] ?? 1)`, since v0.10), the branches of an `if` and a `match`, the arithmetic operators (`return 1 + 2;` in a `uint` function gives `(+ u1 u2)`), `??`, and the names of point 3. It passes through nothing else: not a function call, a parameter, a variable or a `clarity` block.

| Written | Type of the literal | Why |
|---|---|---|
| `amount + 1`, `amount > 0`, `amount == 5` (`amount: uint`) | `uint` | `uint` neighbour |
| `stx.transfer(1, a, b)`, `coin.mint(10, to)`, `balances[who] = 0`, `slots[0]` | `uint` | Parameter, value and key declared `uint` |
| `state total: uint = 0;`, `let x: uint = 1;`, `total += 1;`, `fungible coin: Token(max_supply: 1_000_000);`, `{ ...entry, amount: 0 }` | `uint` | Declared type, type of the field replaced by a spread |
| `return ok(0);` in a `Result<uint, uint>` function, `require(c, err(404));` | `uint` | Return type |
| `const ERR = err(100);` then `require(c, ERR)` in a `Result<bool, uint>` function | `uint` | Use of the name |
| `let fee = 3; … amount + fee` | `uint` | Use of the name |
| `return 1 + 2;` in an `int` function, `let x = 1;` never confronted with a `uint`, `print(1)` | `int` | Nothing requires a `uint`: Clarity's default |
| `price() + 1`, `price` being a read-only function of a Clarity dependency given without its interface | `int` | The type checker does not know the type of the neighbour: write `1u` |
| `const UNUSED = err(1);` never used | `int` | No use |

**What is refused.** A literal does not change sign or value.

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

- A negative literal is never a `uint`: `count = -1` is an error where `count` is a `uint`.
- A name has a single type: `const STEP = 5;` added to a `uint` and then to an `int` is an error, reported on the `int` use. Annotate it (`const STEP: int = 5;`) or declare two constants.
- A value that is not made of literals only is not converted: in `a + (b + 1)` with `b: int`, the error stays on `b + 1`.
- Out of range: above 2^128 - 1, the literal is refused when it is read (`integer out of range`). Between 2^127 and 2^128 - 1 it can only be a `uint`: accepted where a `uint` is required (`const MAX = 340282366920938463463374607431768211455;` compared with a `uint`), refused elsewhere (`` this literal exceeds the bound of an int (2^127 - 1) and nothing in its context makes it a uint; for a uint, write the suffix `u` ``).

**What does not change.** The `u` suffix is still accepted everywhere, and is still needed where the type checker does not know the type (the result of a Clarity dependency given without its interface, a `clarity` block). A literal is read as a `uint` only where step 9a of v0.9 refused it as an `int`: a program that compiled therefore keeps each of its literals, and its Clarity, byte for byte. Only programs that were refused before are now accepted. The counterpart of rule 3: the type of a `const` or a `let` without annotation depends on its uses. `const FEE = 10;` used only in `print(FEE)` is an `int`, and becomes a `uint` the day it is added to a `uint`; to fix the type, annotate it (`const FEE: uint = 10;`) or add the suffix.

**Measurement.** The examples and the corpus ports wrote 103 `u` suffixes. 98 were removed without changing one byte of the generated Clarity. The 5 that remain, in the port of `zonefile-resolver`, are the two cases of the table: two error constants that the contract never uses, and three literals next to a result of BNS-V2, a Clarity dependency whose body the type checker does not read.

### Types are those that Clarity infers

The type checker applies the rules of the Clarity type checker (stacks-core, `admits_type` and `least_supertype`, and the rules that the registry references with `type_rule`). Three consequences show in the messages:

- **The type of a function is the type of its body.** The declared type only has to admit it. `private fn name(): Ascii<32> { return "lucid"; }` is an `Ascii<5>` for its callers, as in the interface that Clarinet reports. A declared length is a bound.
- **`_` is a type that Clarity could not determine.** `none` is a `_?`, `ok(true)` a `Result<bool, _>`, `[]` a `List<_, 0>`. These values are admitted wherever the declared type fits: `Result<bool, _>` by `Result<bool, uint>`. Clarity, on the other hand, refuses to open an undetermined side: `f()?` when `f` never returns `err(…)`, or `match ok(1u) { … }`, are errors, reported as such. `absent() ?? 0u`, on a function that always returns `none`, is refused too (`` `??` on a value that is always none: the type of its content is undetermined ``): since v0.13 its Clarity would be `(default-to u0 (absent))`, which Clarity accepts, so this refusal is a rule of Lucid, kept because such a default can only be a mistake.
- **Every early exit counts.** The value of a `require`, of a `?? return`, of a guard, and what `?` propagates must be admitted by the declared type, like the final value.

### What the type checker checks

| Construct | Check |
|---|---|
| Function | Each returned value (final value, branch of an `if` or a `match`, early exit) against the declared type; the error points at the faulty branch |
| Annotated `const` and `let`, `state`, assignment, token supply cap | The declared type admits the value, lengths included |
| Integer literal without suffix | `uint` where the context requires one, `int` elsewhere; negative or out of range refused (see [Integer literals](#integer-literals-the-u-suffix-is-optional)) |
| `+ - * / %`, `< > <= >=`, `== !=`, `&& \|\| !`, `-x` | Integer operands of the same signedness, comparable, of compatible types, booleans |
| `& \| ^ ~ **`, `<< >>` (v0.14) | Integer operands of the same signedness; the amount of a shift a `uint` whatever the value shifted; on booleans, the logical operator in the message (`&&`, `\|\|`, `!=`), and `~x` for `!x` on an integer |
| `x ?? d`, `x?`, `x!`, `x ?? return e` | `x` optional or `Result` as the case requires, type of the default, propagated value against the declared return type |
| `if`, `match`, `if let` | Boolean condition, optional or `Result` subject (`some`, or `ok` and `err`), branches of the same type when the construct is a value; used as a statement (v0.11), its branches are not joined and each `return` that ends one is an early exit, typed against the declared return type |
| Statement | No response left unhandled |
| Call of a function of the contract, of a trait method, of a function of a Lucid contract of the project or given with `--dep NAME=File.luc` | Number and type of the arguments; the result has the inferred type |
| Call of a Clarity dependency | Number and type of the arguments; a public function returns a response; with the interface beside its source (v0.15), the result of each function |
| Maps, tokens, `stx.*`, context, value methods, list and tuple literals, fields | Keys, values, identifiers, amounts, receiver, existing field |
| `xs.map(f, …)`, `xs.filter(f)`, `xs.fold(f, initial)` | Number of parameters of `f`, element type of each sequence, `bool` returned for `filter`, initial value and result against the accumulator for `fold`; the result has the type that Clarity infers (see [Lists](lists.md)); since v0.11, `fold` parameters in the order of a `reduce` give a single error |
| `xs.as_max_len(n)`, `xs[i]`, `xs.slice(a, b)`, `xs.replace_at(i, x)` | Receiver that is a sequence, `uint` indexes, element of the sequence's type; the result is optional |
| `clarity::name(…)` | Signature from the registry (`typing` in [primitives.json](../src/primitives.json)) or the generic rule of stacks-core |
| `x.sha256()`, `b.to_uint_le()`, `n.to_ascii()`, `s.parse_int()`, `n.sqrt()`, `p.is_standard()`… (v0.14) | The receiver has the type the primitive takes, refused in the terms of the method (`` `.to_int()` applies to a uint, found int ``); the result has the type of the primitive. `x.to_ascii()` is `int-to-ascii` on a number, `to-ascii?` on another value |
| `r.ok()`, `r.err()` (v0.14) | `r` is a `Result`; the side read is the type of the optional. Written as a `match` (alone, `?? d`), both types of `r` must be known; under `!` and `?? return`, only its error type |
| `as contract`, `restrict assets` | Owner, allocations, body that does not end with a response; the block is a `Result<T, uint>` |
| `m[k] = v;`, `x op= e;` (v0.11) | Key admitted by `K`, value by `V`; numeric variable and a value of its type for `op=` |
| `readonly fn` (v0.12) | Nothing that Clarity counts as a write, followed through the functions it calls (see [Read-only functions](#read-only-functions-what-clarity-counts-as-a-write)) |
| `{ ...base, f: x }` (v0.11), `{ f: x, ...base }` (v0.14) | Base that is a tuple, and not an optional; the result has the type that Clarity gives to `merge`, the later part winning (written last, the base keeps its fields and their types); towards typed storage, an unknown field is named with the close field |
| `block.info(h).p`, `block.tenure_info(h).p`, `block.burn_info(bh).p` (v0.12) | A `uint` height; the result is the type of the property, optional (`block.info(h).time` is a `uint?`) |
| `from_consensus_buff<T>(b)`, `to_consensus_buff(x)` (v0.12) | A buffer of at most 1,048,576 bytes to decode, and a result `T?` (`T??` for an optional `T`, with a hint); the encoding is a `Buff<N>?`, `N` computed as Clarity computes it from the type of `x` (see [Consensus encoding](stdlib.md#consensus-encoding)) |

### Read-only functions: what Clarity counts as a write

A `readonly` function writes nothing: Clarity checks it before deployment, and since v0.12 the type checker checks it first, with the same rule, at the operation that writes. The rule is that of the read-only checker of Clarity (stacks-core 4.1.0, `clarity/src/vm/analysis/read_only_checker/mod.rs`), verified with `clarinet check` (Clarinet 4.2.0) on each case of the table:

| Counted as a write | Not a write |
|---|---|
| The thirteen primitives that write: `x = e`, `x op= e` and `m[k] = v` (`var-set`, `map-set`), `m.set`, `m.insert`, `m.delete`, `t.mint`, `t.burn`, `t.transfer` of a token, `stx.transfer`, `stx.transfer_memo`, `stx.burn`, and their `clarity::` or `clarity` block forms | Reading: `m[k]`, a state variable, `t.balance_of`, `t.owner_of`, `t.total_supply`, `stx.balance_of`, `stx.account`, `block.…`, `tx.…` |
| A call of a function of the contract whose body writes, `public` or `private`, through any number of calls | A function of the contract whose body writes nothing, `public` included; `print` |
| Such a function given to `map`, `filter` or `fold`: Clarity reads `xs.map(f)` as an application of `f` | A `readonly` function, or any function that writes nothing, given to `map`, `filter` or `fold` |
| A call through a trait (`t.price(1)` with `t: Trait<I>`): the contract called is only known when the function runs | A read-only function of another contract, named by its literal: `.oracle.price(1)`, or by an import, `oracle.price(1)` after `import oracle from .oracle;` (v0.12), which is the literal |
| A call through a constant that holds a contract literal (`ORACLE.price(1)`, with `const ORACLE = .oracle;`): Clarity takes the constant for a trait, whatever the function | `as contract` and `restrict assets` whose body writes nothing: their allowances read nothing |
| A call of a public function of another contract (`.ledger.credit(…)`), whatever it does | The value of a constant, the initial value of a `state`, the supply cap of a token: they are evaluated once, at deployment, and need not be read-only |

A write counts wherever it stands: in a branch that never runs, after a `return` that always happens first, in the binding of an unused `let`. Clarity reads the code, it does not run it. A function that writes is only refused in a `readonly` function, or in a function that a `readonly` function calls.

The diagnostic is given at the operation, with the chain of calls that leads to the write when it is indirect, and Clarinet is not called:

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

Clarinet reported only the first, at the start of the function, as `expecting read-only statements, detected a writing operation`. The call through a constant is a trap of Clarity: `(contract-call? ORACLE price u1)` is refused in a read-only function, `(contract-call? .oracle price u1)` is accepted. Since step 12d, a contract imported by name gives the second form at each use, and the diagnostic gives the import; the constant stays accepted elsewhere, with its Clarity. The checker also reads the Clarity written in a `clarity` block, in a function body or in the body of a function the block defines: a writing primitive, a call of a function of the contract, `map`, `filter` or `fold` of one, a `contract-call?` through a name. What it cannot tell is left to Clarinet: a `contract-call?` written in a block with a contract literal, and a call of a contract that is not known while compiling.

### What is left to Clarinet

The type checker never refuses a program that Clarinet accepts. As soon as a construct escapes it, it gives that construct an unknown type, which every rule accepts, and Clarinet decides:

- the content of a `clarity<T> { … }` or `clarity { … }` block: `T` bounds the type of the value, without its lengths being compared; a function defined in a block has the parameters it declares and an unknown result;
- the result of a function of a Clarity dependency given without its interface, whose body is not read (a public function is a `Result` whose two sides are unknown);
- the conformance of a contract to a trait (`implements`, a contract literal passed for a `Trait<I>`), the comparison of two traits;
- an encoding whose bound exceeds 1,048,571 bytes, which Clarinet refuses (`created a type which was greater than maximum allowed value size`), and the bound of an encoding of several contract literals mixed (`if c { .a } else { .b }`), for which Clarinet decides;
- the checks that are not type checks: recursion, costs, a reserved name defined in a `clarity` block, the existence of a published contract that is not declared as a dependency (the compiler refuses the other reserved names and unknown contracts itself, see [Collisions detected before Clarinet](naming.md#collisions-detected-before-clarinet)); for read-only functions, a `contract-call?` written in a `clarity` block with a contract literal, and a call of a contract that is not known while compiling (since v0.12, everything else that writes is refused by the type checker, see [Read-only functions](#read-only-functions-what-clarity-counts-as-a-write)).

Unknown names and misplaced forms are still reported by the compiler, before type errors. Clarinet then validates the generated contract, then the annotations on an instrumented copy, as in v0.8.
