# Lists: `map`, `filter`, `fold`, `as_max_len` and brackets

Added in v0.10. Walking, filtering, reducing, bounding and indexing a sequence are written in Lucid: the last four `clarity` blocks of the corpus have disappeared, and the produced Clarity is the one you would write by hand.

```lucid
contract Payouts {
    struct Payment { to: principal, ustx: uint }

    const ERR_FULL = err(100);
    state history: List<uint, 50> = [];

    private fn send(payment: Payment): Result<bool, uint> {
        return stx.transfer(payment.ustx, tx.sender, payment.to);
    }
    // fold calls f(element, accumulator): the first error is kept.
    private fn first_error(result: Result<bool, uint>, prior: Result<bool, uint>): Result<bool, uint> {
        return match prior { ok(_done) => result, err(code) => err(code) };
    }
    private fn amount_of(payment: Payment): uint { return payment.ustx; }
    private fn is_large(amount: uint): bool { return amount >= 1_000_000; }

    public fn pay_all(payments: List<Payment, 20>): Result<uint, uint> {
        payments.map(send).fold(first_error, ok(true))?;
        let total = payments.map(amount_of).fold(clarity::`+`, 0);
        history = history.append(total).as_max_len(50) ?? return ERR_FULL;
        return ok(total);
    }
    readonly fn large_payouts(): List<uint, 50> { return history.filter(is_large); }
    readonly fn payout(i: uint): uint? { return history[i]; }
}
```

```clarity
(define-public (pay-all (payments (list 20 (tuple (to principal) (ustx uint)))))
  (begin
    (try! (fold first-error (map send payments) (ok true)))
    (let ((total (fold + (map amount-of payments) u0)))
      (var-set history (unwrap! (as-max-len? (append (var-get history) total) u50) ERR_FULL))
      (ok total))))

(define-read-only (large-payouts)
  (filter is-large (var-get history)))

(define-read-only (payout (i uint))
  (element-at? (var-get history) i))
```

| Lucid form | Generated Clarity | Result |
|---|---|---|
| `xs.map(f)` | `(map f xs)` | `List<R, N>`: the result of `f` for each element |
| `xs.map(f, ys, zs)` | `(map f xs ys zs)` | `List<R, min(N, M, …)>`: `f` receives one element of each sequence, up to the end of the shortest |
| `xs.filter(f)` | `(filter f xs)` | The type of `xs`: the elements for which `f` returns `true` |
| `xs.fold(f, initial)` | `(fold f xs initial)` | The last result of `f(element, accumulator)`; `initial` if `xs` is empty |
| `xs.as_max_len(20)` | `(as-max-len? xs u20)` | `List<T, 20>?`: `none` if the actual length exceeds 20 |
| `xs[i]` | `(element-at? xs i)` | `T?`: `none` beyond the length |
| `xs.slice(from, to)` | `(slice? xs from to)` | The type of `xs`, optional: the elements with index `from` to `to - 1` |
| `xs.replace_at(i, x)` | `(replace-at? xs i x)` | The type of `xs`, optional: `none` if `i` is out of bounds |

All these forms apply to the four sequence types of Clarity. On a string or a buffer, the element is a string or a buffer of length 1: `text.filter(is_vowel)` returns an `Ascii<N>`, `bytes.map(is_zero)` a `List<bool, N>`, `text[0]` an `Ascii<1>?`. The receiver is evaluated first, then the other arguments, in source order.

## The function is a name

Clarity has neither function values nor closures: `map`, `filter` and `fold` read a function name, resolved at compile time. In Lucid, the argument `f` is therefore:

- the name of a function of the contract, `private`, `readonly` or `public`, declared before or after; a function defined in a `clarity { … }` block also works;
- or `clarity::name` for one of the 43 native functions that Clarity admits in that place, its "simple" functions: arithmetic and bits (`` clarity::`+` ``, `` clarity::`*` ``, `clarity::mod`, `clarity::pow`…), comparisons (`` clarity::`>` ``), `clarity::and`, `clarity::or`, `clarity::not`, conversions (`clarity::to_int`, `clarity::to_uint`, `clarity::int_to_ascii`, `clarity::buff_to_uint_be`…), hashes (`clarity::sha256`, `clarity::keccak256`…), `clarity::stx_get_balance`, `clarity::stx_account`, `clarity::is_standard`, `` clarity::`stx-burn?` ``, `` clarity::`principal-destruct?` ``, `` clarity::`contract-hash?` ``. The registry marks them `"callback": true`.

Everything else is refused, at the position of the argument:

```text
unknown function `triple`: `map` expects the name of a function of the contract (private, readonly or public), or `clarity::name` for a simple native function; available names: apply, double
`g` is a local binding, not a function: Clarity has no function values. `map` expects the name of a function of the contract (private, readonly or public), or `clarity::name` for a simple native function
`len` cannot be passed to `map`: Clarity accepts there only its simple native functions (arithmetic, comparisons, and, or, not, conversions, hashes…), not its special forms. Write a private function that calls it (Lucid form: `sequence.len()`)
```

The applied function can have effects (write, `print`, transfer), in the order of the elements. As in Clarity, a function that writes cannot be applied from a `readonly` function: the type checker refuses it, since v0.12 (`` `xs.map(bump)` writes: `bump` (line 3) writes state variable `n` at line 4, but `f` is declared readonly… ``), where Clarinet said `expecting read-only statements, detected a writing operation` (see [Read-only functions](types.md#read-only-functions-what-clarity-counts-as-a-write)). A `public` function is applied like any other; it returns one response per element, and the failure of one element does not stop the following ones (see [Pitfalls](#pitfalls)).

## Typing rules

The type checker applies the rules of the Clarity analyser (`check_special_map`, `check_special_filter`, `check_special_fold`, `check_special_as_max_len` of stacks-core 4.1.0) and gives its diagnostics in Lucid terms, on the faulty expression.

| Rule | Diagnostic, and underlined expression |
|---|---|
| `map`: `f` has as many parameters as there are sequences; `filter`: one; `fold`: two, the element then the accumulator | `` `.map(f, …sequences)` calls `add` with an element of the sequence: it must have 1 parameter, but it declares 2 (n: uint, acc: uint) ``, on `add` |
| Each parameter admits the type of the elements of its sequence | `` `.map(f, …sequences)`: `inc` expects a parameter `n` of type uint, but the elements of this sequence are of type int ``, on the sequence |
| `filter`: `f` returns exactly a `bool` | `` `.filter(f)` keeps the elements for which the function returns true: `inc` must return a bool, but it returns uint ``, on `inc` |
| `fold`: the second parameter of `f` admits the initial value… | `` `.fold(f, initial)`: `add` receives the accumulator in its parameter `acc`, of type uint, but the initial value is of type bool ``, on the initial value |
| …and the result of `f`, which is the accumulator of the next call | `` `.fold(f, initial)`: the result of each call is the accumulator of the next one, but `grow` returns List<uint, 4>, which its parameter `acc`, of type List<uint, 3>, does not accept; the maximum length of the value (4) exceeds the declared bound (3). To return to the declared bound: `.as_max_len(3)`, which returns an optional value (none if the actual length exceeds 3) ``, on `grow` |
| The receiver and each sequence of `map` are a list, a buffer or a string | `` `.map(f, …sequences)` applies to a list, a buffer or a string, found uint `` |
| The list is not the literal `[]`: Clarity cannot type its elements | `` `.map(f, …sequences)` on a list that is always empty: the type of its elements is undetermined `` |
| Native function: it accepts these types | `` `.fold(f, initial)`: the native function `+` does not accept the element then the accumulator, of types (uint, bool) ``, on `clarity::…` |
| `xs[i]`: `xs` is a sequence, `i` a `uint` | `` brackets read a map (`m[key]`) or an element of a list, a buffer or a string (`xs[i]`), but this value is of type uint `` |

The result types are those that Clarity infers, and the concordance oracle compares them with the interface reported by Clarinet:

- `map`: `List<R, n>`, where `R` is the type returned by `f` and `n` the smallest of the declared bounds of the sequences;
- `filter`: the type of the sequence, bound included;
- `fold`: the smallest type that admits both the initial value and the result of `f` (for an empty sequence, `fold` returns the initial value). `xs.fold(push, [])` with `push` returning a `List<uint, 10>` is a `List<uint, 10>`; `xs.fold(first_error, ok(true))` a `Result<bool, uint>`;
- `as_max_len(n)`: the same sequence under the bound `n`, optional. The bound can be smaller or larger than the original bound;
- `xs[i]`, `slice`, `replace_at`: optional.

Literals without suffix follow the usual rule: `xs.fold(sum, 0)`, `[1, 2, 3].map(double)`, `xs[0]`, `xs.slice(0, 2)` and `` xs.fold(clarity::`+`, 0) `` are written without `u` when the function or the position requires a `uint`.

## Bounding a list: `as_max_len`

`xs.append(x)` returns a list whose bound is the bound of `xs` plus one. It therefore does not fit in a variable with the same bound, and the type checker says what to write:

<!-- lucid program Multisig.luc
contract Multisig {
    state approvals: List<principal, 20> = [];
    public fn approve(): Result<bool, uint> {
        approvals = approvals.append(tx.sender);
        return ok(true);
    }
}
-->
```text
Multisig.luc:4:21: error: assignment of `approvals`: the state variable is declared List<principal, 20>, but this value is of type List<principal, 21>; the maximum length of the value (21) exceeds the declared bound (20). `append` returns a list whose bound is the bound of the list plus one. To return to the declared bound: `xs.append(x).as_max_len(20)`, which returns an optional value (none if the list is already full), to handle with `?? return e`, `?? default` or `!`
 4 |         approvals = approvals.append(tx.sender);
   |                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

`as_max_len(n)` checks the actual length at run time and returns an optional value, handled like any other:

```lucid fragment
approvals = approvals.append(tx.sender).as_max_len(20) ?? return ERR_FULL;   // (unwrap! (as-max-len? (append …) u20) ERR_FULL)
let next = approvals.append(tx.sender).as_max_len(20)!;                      // (unwrap-panic (as-max-len? …)): aborts if the list is full
let short = names.as_max_len(3) ?? [];                                       // empty list if names has more than 3 elements
```

The bound is a literal, from 0 to 4,294,967,295, with or without the `u` suffix: Clarity reads it at compile time, like the bound of a `List<T, N>` type. A constant, a parameter or a computation is refused (`` `as_max_len` expects a literal bound… ``).

## Brackets: map or sequence

`m[key]` remains the read of a map (`map-get?`) when `m` is the name of a map of the contract. On any other expression, brackets read an element of a sequence (`element-at?`): `xs[0]`, `PRIMES[i] ?? 0`, `entry.tags[1]`, `xs.map(double)[0]`, `"abc"[2]`. A map is a name and not a value: that is what decides, then the type checker checks that the indexed value is a sequence and the index a `uint`. Both reads return an optional value. To index a list stored in a map, handle the absence first: `(history[who] ?? [])[0]`. `xs.element_at(i)` is still accepted and produces the same Clarity.

## What Lucid does not add, and why

**No arrow functions.** `xs.map(x => x * 2)` is refused, with the form to write. An arrow function without capture could be lowered to a generated private function, but three things stand against it. It could read neither a parameter nor a binding of the function that uses it (`xs.map(x => x * factor)` is the first need, and Clarity does not allow it): the form would promise more than it delivers. `return`, `x?` and `require` written in the arrow would exit the generated function and not the function being read, which v0.8 made impossible everywhere else. And the published contract would contain `lucid-fn-N` functions that nobody wrote, in its interface as in its costs. A named function says the same thing without hiding anything. To carry a context from one element to the next, the accumulator of `fold` is a tuple: `xs.fold(step, { factor: factor, sum: 0 })`.

**No `for` loop.** Clarity has no loops, and a loop body would assume mutable bindings and an early exit from the enclosing function, which neither `map` nor `fold` can provide. `for x in xs { … }` is refused with the same advice: `map`, `filter` or `fold` with a named function.

## Pitfalls

- **The parameter order of `fold`.** Clarity calls `f(element, accumulator)`, the reverse of a `reduce`. When both parameters have the same type, a function written in the other order compiles and computes something else: `xs.fold(sub, 100)` with `fn sub(acc: uint, n: uint)` subtracts the accumulator from the element. Since v0.11, the [`fold-order`](warnings.md) warning reports it when the reverse order also type-checks and the parameter names give it away (a first parameter named `acc`, `total`, `prior`…, a second named `x`, `item`, `entry`…), and also for a native function that is not commutative (`` clarity::`-` ``, `` clarity::`/` ``, `clarity::mod`, `clarity::pow`, the shifts). When only the reverse order type-checks, the error is unique: `` … but its parameters are in the reverse order: the element, of type bool, would go into `acc`, of type uint, and the accumulator into `flag`. Clarity passes the element first, unlike reduce: declare `fn tally(flag: bool, acc: uint)` ``.
- **A list of responses is not a response.** `amounts.map(pay);` left as a statement compiles in Clarity even if `pay` returns a `Result`: no failure aborts the transaction. Lucid reports it with the [`unchecked-responses`](warnings.md) warning; the idiom is `amounts.map(pay).fold(first_error, ok(true))?`, as in the example above.
- **The literal empty list.** `[].map(f)`, `[].filter(f)` and `[].fold(f, x)` are refused, as in Clarity: the type of the elements of `[]` is undetermined. An empty list of known type (parameter, variable, `let xs: List<uint, 5> = [];`) poses no problem: `map` and `filter` return an empty list, `fold` the initial value.
- **`x!` on an exceeded bound** aborts the transaction without an error code (`unwrap-panic` warning); prefer `?? return ERR`.
