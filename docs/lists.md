# Lists

A list has a maximum length in its type, `List<uint, 20>`, and Clarity has no loop: `map`, `filter` and `fold` walk a list with a function of the contract, given by its name.

## `map`

`xs.map(f)` calls `f` on each element and gives the list of the results, with the bound of `xs`.

```lucid
private fn fee_of(amount: uint): uint {
    return amount / 100;
}

readonly fn fees(amounts: List<uint, 20>): List<uint, 20> {
    return amounts.map(fee_of);
}
```

```clarity
(define-read-only (fees (amounts (list 20 uint)))
  (map fee-of amounts))
```

With several lists, `xs.map(f, ys)` gives `f` one element of each, and stops at the end of the shortest.

## `filter`

`xs.filter(f)` keeps the elements for which `f` returns `true`. The result has the type of `xs`, bound included.

```lucid
private fn is_large(amount: uint): bool {
    return amount >= 1_000_000;
}

readonly fn large(amounts: List<uint, 20>): List<uint, 20> {
    return amounts.filter(is_large);
}
```

```clarity
(define-read-only (large (amounts (list 20 uint)))
  (filter is-large amounts))
```

## `fold`

`xs.fold(f, initial)` calls `f(element, accumulator)` on each element in turn, starting from `initial`, and gives the last result; on an empty list, `initial`.

```lucid
private fn add(amount: uint, sum: uint): uint {
    return sum + amount;
}

readonly fn total(amounts: List<uint, 20>): uint {
    return amounts.fold(add, 0);
}
```

```clarity
(define-read-only (total (amounts (list 20 uint)))
  (fold add amounts u0))
```

The element comes first, the accumulator second: the reverse of a `reduce` in most languages. When both have the same type, a function written the other way round compiles and computes something else. The compiler warns when the names give it away:

<!-- lucid program Fold.luc
contract Fold {
    private fn sub(acc: uint, x: uint): uint {
        return acc - x;
    }

    readonly fn left(amounts: List<uint, 20>): uint {
        return amounts.fold(sub, 1000);
    }
}
-->
```text
Fold.luc:7:29: warning[fold-order]: `sub` is called as sub(element, accumulator), but its first parameter is named `acc`: Clarity passes the element first, the reverse of reduce. Both have the type uint: the swap compiles. Declare `fn sub(x: uint, acc: uint)`, or @allow(fold-order)
 7 |         return amounts.fold(sub, 1000);
   |                             ^^^
```

It warns as well for a native function whose order matters, such as `` clarity::`-` ``.

## The function is a name

Clarity has no function values. The `f` of `map`, `filter` and `fold` is the name of a function of the contract, `private`, `readonly` or `public`, or `clarity::name` for a simple native function: arithmetic, comparisons, `and`, `or`, `not`, conversions, hashes. ``xs.fold(clarity::`+`, 0)`` is `(fold + xs u0)`.

There are no arrow functions and no `for` loop: the compiler refuses them and asks for a named function. A function of the contract cannot read the parameters of the function that calls it; to carry a value through a `fold`, make the accumulator a tuple:

```lucid
private fn scale(amount: uint, acc: { factor: uint, sum: uint }): { factor: uint, sum: uint } {
    return { ...acc, sum: acc.sum + amount * acc.factor };
}

readonly fn scaled_total(amounts: List<uint, 20>, factor: uint): uint {
    return amounts.fold(scale, { factor: factor, sum: 0 }).sum;
}
```

```clarity
(define-private (scale (amount uint) (acc { factor: uint, sum: uint }))
  (merge acc { sum: (+ (get sum acc) (* amount (get factor acc))) }))

(define-read-only (scaled-total (amounts (list 20 uint)) (factor uint))
  (get sum (fold scale amounts { factor: factor, sum: u0 })))
```

`f` runs on the elements in order, with its effects: writes, events, transfers. From a `readonly` function, `f` must write nothing ([Read-only functions](types.md#read-only-functions)).

## A list of responses

When `f` returns a `Result`, `xs.map(f)` gives a list of responses, and a list of responses is not a response: one failure does not stop the others, nor the transaction. The compiler warns when such a list is left as a statement (`unchecked-responses`). To fail on the first error, fold the list into one response and pass it on with `?`:

```lucid
contract Payouts {
    struct Payment { to: principal, ustx: uint }

    private fn send(payment: Payment): Result<bool, uint> {
        return stx.transfer(payment.ustx, tx.sender, payment.to);
    }

    private fn first_error(
        result: Result<bool, uint>,
        prior: Result<bool, uint>,
    ): Result<bool, uint> {
        return match prior {
            ok(_done) => result,
            err(code) => err(code),
        };
    }

    public fn pay_all(payments: List<Payment, 20>): Result<bool, uint> {
        payments.map(send).fold(first_error, ok(true))?;
        return ok(true);
    }
}
```

```clarity
(define-public (pay-all (payments (list 20 { to: principal, ustx: uint })))
  (begin
    (try! (fold first-error (map send payments) (ok true)))
    (ok true)))
```

Every transfer is attempted; when one fails, `?` leaves with the first error, and the public function undoes the transfers that succeeded.

## Bounding a list: `as_max_len`

`xs.append(x)` gives a list whose bound is the bound of `xs` plus one, so it does not fit back where `xs` came from:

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

`xs.as_max_len(n)` checks the actual length when the code runs, and gives an optional: `none` when the list holds more than `n` elements.

<!-- lucid context: const ERR_FULL = err(100); state approvals: List<principal, 20> = []; -->
```lucid
public fn approve(): Result<uint, uint> {
    approvals = approvals.append(tx.sender).as_max_len(20) ?? return ERR_FULL;
    return ok(approvals.len());
}
```

```clarity
(define-public (approve)
  (begin
    (var-set approvals (unwrap! (as-max-len? (append (var-get approvals) tx-sender) u20) ERR_FULL))
    (ok (len (var-get approvals)))))
```

The bound `n` is a literal, as in a `List<T, N>` type. Forcing the result with `!` aborts the transaction once the list is full; `?? return e` reports it.

## Reading an element

`xs[i]` reads the element at index `i`, from 0, as an optional: `none` past the end. `xs.slice(from, to)`, the elements from `from` to `to - 1`, and `xs.replace_at(i, x)` give optionals too.

<!-- lucid context: const ERR_RANGE = err(400); -->
```lucid
state history: List<uint, 50> = [];

readonly fn payout(i: uint): uint? {
    return history[i];
}

public fn correct(i: uint, amount: uint): Result<bool, uint> {
    history = history.replace_at(i, amount) ?? return ERR_RANGE;
    return ok(true);
}
```

```clarity
(define-read-only (payout (i uint))
  (element-at? (var-get history) i))

(define-public (correct (i uint) (amount uint))
  (begin
    (var-set history (unwrap! (replace-at? (var-get history) i amount) ERR_RANGE))
    (ok true)))
```

A list is a value: `history[i] = amount` is refused, and `replace_at` gives the new list to store. Brackets after the name of a map read the map; a list held in a map entry is indexed once its absence is handled, `(queues[who] ?? [])[0]`. `map`, `filter`, `fold`, `as_max_len`, brackets, `slice` and `replace_at` also apply to strings and buffers, an element being a string or a buffer of length 1: `text[0]` is an `Ascii<1>?`. `replace_at` on a string or a buffer takes an element of length 1: the compiler refuses an empty one, `0x` or `""`, and one that is empty at run time, a `Buff<1>` argument given `0x`, aborts the call.
