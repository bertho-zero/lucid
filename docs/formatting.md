# Formatting

`lucidc fmt` lays out Lucid sources in the one layout of Lucid, which has no options. It changes only spaces, line breaks and trailing commas, so the Clarity that the compiler produces stays the same, byte for byte.

## Formatting files

`lucidc fmt` rewrites in place each file that changes, and prints nothing when all goes well:

```bash
lucidc fmt                  # the project of lucid.json, and the files it imports
lucidc fmt src/Token.luc    # files
lucidc fmt src              # the .luc files of a folder, at any depth
lucidc fmt - < Token.luc    # standard input to standard output, for an editor
```

A file that the parser refuses is left as it is, with the errors that `lucidc` gives, and the exit status is 1. `--exclude PATH` leaves out a file or the files of a folder. A project that pins another version of the compiler is refused, as by `lucidc build`: another version may lay out the sources otherwise.

An editor formats through the language server ([Editors](editors.md)). In the [playground](https://bertho-zero.github.io/lucid/playground/), *Format*, or Shift+Alt+F, lays out the Lucid file in the editor as `lucidc fmt` lays out a file, with the same formatter built into the page, and refuses a file that does not parse with the same error.

## The layout

Four spaces per level, at most 100 characters per line, one space around an infix operator, after a comma and a colon, and inside the braces of a tuple:

```lucid unformatted
contract Counter{
  const STEP=1;
  state count:uint=0;
  public fn increment(by:uint):Result<uint,uint>{
      count=count+by*STEP;
      return ok(count);
  }
}
```

```lucid
contract Counter {
    const STEP = 1;
    state count: uint = 0;
    public fn increment(by: uint): Result<uint, uint> {
        count = count + by * STEP;
        return ok(count);
    }
}
```

Every token stays as written: names, numbers such as `1_000_000`, strings and parentheses, none added or removed. Every comment stays, its text unchanged. A line longer than 100 characters stays when nothing in it can break, a long string or comment.

## Checking the layout

`lucidc fmt --check` writes nothing, and fails on each file that `lucidc fmt` would change, at its first line that changes. On the first `Counter` above:

```text
$ lucidc fmt --check Counter.luc
Counter.luc:1:1: error: not formatted from this line on: `lucidc fmt` rewrites it
 1 | contract Counter{
   | ^^^^^^^^^^^^^^^^^
lucidc: error: 1 file is not formatted: `lucidc fmt` rewrites it
```

In a continuous integration, after the build:

```yaml
- run: lucidc fmt --check
```

`--message-format json` gives these errors as JSON, like any diagnostic ([Diagnostics as JSON](project.md#diagnostics-as-json)).

## Blank lines

One blank line is kept between two items, and two or more become one. None stays after `{`, before `}`, or at the start and the end of the file.

```lucid unformatted
contract Ledger {

    map balances: Map<principal, uint>;



    public fn credit(amount: uint): Result<uint, uint> {

        let total = (balances[tx.sender] ?? 0) + amount;
        balances[tx.sender] = total;

        return ok(total);

    }
}
```

```lucid
contract Ledger {
    map balances: Map<principal, uint>;

    public fn credit(amount: uint): Result<uint, uint> {
        let total = (balances[tx.sender] ?? 0) + amount;
        balances[tx.sender] = total;

        return ok(total);
    }
}
```

## Blocks

A function body always breaks, one statement per line, and so does any block that holds a statement. A block that holds only a value stays on one line when it fits: `if c { a } else { b }`, an arm of `match`, the body of an asset block.

```lucid unformatted
readonly fn total(a: uint, b: uint): uint { return a + b; }
readonly fn larger(a: uint, b: uint): uint { if a > b { return a; } return b; }
readonly fn smaller(a: uint, b: uint): uint { return if a < b { a } else { b }; }
```

```lucid
readonly fn total(a: uint, b: uint): uint {
    return a + b;
}
readonly fn larger(a: uint, b: uint): uint {
    if a > b {
        return a;
    }
    return b;
}
readonly fn smaller(a: uint, b: uint): uint {
    return if a < b { a } else { b };
}
```

## `match`

A `match` always breaks: one arm per line, each followed by a comma.

```lucid unformatted
readonly fn or_zero(o: uint?): uint { return match o { some(v) => v, none => 0 }; }
```

```lucid
readonly fn or_zero(o: uint?): uint {
    return match o {
        some(v) => v,
        none => 0,
    };
}
```

## Lists

Parameters, arguments, a list, a tuple or the fields of a struct stand on one line when they fit. Otherwise they break one item per line, each followed by a comma, and the closing bracket goes on its own line. A tuple, a list, an `if` or a `match` that is the last argument of a call breaks alone if that is enough: `print({` … `})`.

```lucid unformatted
struct Point { x: int, y: int, }
public fn register(name: Ascii<32>, owner: principal, expires_at: uint, renewable: bool): Result<bool, uint> {
    print({ event: "register", name: name, owner: owner, expires_at: expires_at, renewable: renewable });
    return ok(true);
}
```

```lucid
struct Point { x: int, y: int }
public fn register(
    name: Ascii<32>,
    owner: principal,
    expires_at: uint,
    renewable: bool,
): Result<bool, uint> {
    print({
        event: "register",
        name: name,
        owner: owner,
        expires_at: expires_at,
        renewable: renewable,
    });
    return ok(true);
}
```

A trailing comma written in a list that fits on one line is removed.

## Operators

A chain of operators that does not fit breaks before each operator, the continuation one level deeper, and `x ?? return e` breaks before `??`. When the condition of an `if` breaks, its `{` goes on a line of its own, so that the body does not line up with the condition.

```lucid unformatted
contract Vault {
    const ERR_NOTHING_WAS_EVER_DEPOSITED_FOR_THIS_PRINCIPAL = err(100);
    const ERR_LOCKED = err(101);
    const LOCKED_UNTIL = 1000;
    map deposits: Map<principal, uint>;

    public fn withdraw(amount: uint): Result<bool, uint> {
        let deposit = deposits[tx.sender] ?? return ERR_NOTHING_WAS_EVER_DEPOSITED_FOR_THIS_PRINCIPAL;
        if amount == 0 || amount > deposit || block.height < LOCKED_UNTIL || tx.sender != contract.caller {
            return ERR_LOCKED;
        }
        deposits[tx.sender] = deposit - amount;
        return ok(true);
    }
}
```

```lucid
contract Vault {
    const ERR_NOTHING_WAS_EVER_DEPOSITED_FOR_THIS_PRINCIPAL = err(100);
    const ERR_LOCKED = err(101);
    const LOCKED_UNTIL = 1000;
    map deposits: Map<principal, uint>;

    public fn withdraw(amount: uint): Result<bool, uint> {
        let deposit = deposits[tx.sender]
            ?? return ERR_NOTHING_WAS_EVER_DEPOSITED_FOR_THIS_PRINCIPAL;
        if amount == 0
            || amount > deposit
            || block.height < LOCKED_UNTIL
            || tx.sender != contract.caller
        {
            return ERR_LOCKED;
        }
        deposits[tx.sender] = deposit - amount;
        return ok(true);
    }
}
```

## Parentheses

A parenthesis that does not fit, or that holds a comment, breaks like the arguments of a call: its content one level deeper, and `)` on its own line, followed by what comes after it.

```lucid unformatted
readonly fn is_provable(version: Buff<1>, size: uint): bool {
    return (
        // p2pkh
        version == 0x00
        // p2sh-p2wpkh
        || version == 0x02
        // p2wpkh
        || version == 0x04) && size == 20;
}
readonly fn keyhash_size(version: Buff<1>): uint {
    if (version == 0x00 // p2pkh
        || version == 0x04 // p2wpkh
    ) { return 20; }
    return 32;
}
```

```lucid
readonly fn is_provable(version: Buff<1>, size: uint): bool {
    return (
        // p2pkh
        version == 0x00
        // p2sh-p2wpkh
        || version == 0x02
        // p2wpkh
        || version == 0x04
    ) && size == 20;
}
readonly fn keyhash_size(version: Buff<1>): uint {
    if (
        version == 0x00 // p2pkh
        || version == 0x04 // p2wpkh
    ) {
        return 20;
    }
    return 32;
}
```

## Types

A type stays on one line. The fields of a `struct`, or of the tuple of a `type` alias, break one per line when they do not fit.

```lucid unformatted
struct Quote { asset: principal, price: uint, decimals: uint, updated_at: uint, source: Ascii<16>, confidence: uint }
readonly fn price_of(asset: principal): Result<{ price: uint, decimals: uint }, uint> { return ok({ price: 1, decimals: 6 }); }
```

```lucid
struct Quote {
    asset: principal,
    price: uint,
    decimals: uint,
    updated_at: uint,
    source: Ascii<16>,
    confidence: uint,
}
readonly fn price_of(asset: principal): Result<{ price: uint, decimals: uint }, uint> {
    return ok({ price: 1, decimals: 6 });
}
```

## Comments

A comment on its own line stays on its own line, at the indentation of the code that follows it. A comment at the end of a line stays there, one space after the code: comments aligned by hand do not stay aligned. A `//` comment ends its line, so the list or the expression that holds one breaks there.

```lucid unformatted
contract Fees {
    /// The fee, in basis points.
    const FEE = 30;      // 0.3 %
    const FLOOR = 1;     // at least one µSTX


    readonly fn fee_of(amount: uint): uint {
        // Rounded down, then raised to the floor.
        let fee = amount * FEE / 10000;
        return if fee < FLOOR { FLOOR } else { fee }; // never zero
    }
}
```

```lucid
contract Fees {
    /// The fee, in basis points.
    const FEE = 30; // 0.3 %
    const FLOOR = 1; // at least one µSTX

    readonly fn fee_of(amount: uint): uint {
        // Rounded down, then raised to the floor.
        let fee = amount * FEE / 10000;
        return if fee < FLOOR { FLOOR } else { fee }; // never zero
    }
}
```

## `clarity` blocks

A `clarity` block is kept as written, the indentation of its lines included, since its text goes into the published Clarity. Only the line of `clarity {` follows the indentation of the contract, so write the block at that indentation.

```lucid unformatted
contract Raw {
  clarity {
    (define-read-only (raw-sum (a uint) (b uint))
      (+ a b))
  }
}
```

```lucid
contract Raw {
    clarity {
    (define-read-only (raw-sum (a uint) (b uint))
      (+ a b))
  }
}
```
