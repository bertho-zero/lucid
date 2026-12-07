# Formatting

`lucidc fmt` lays out Lucid sources in one way, which has no options, in the manner of `gofmt`, `rustfmt` and `zig fmt`: the layout of a contract stops being a matter of taste, and a review reads what changed. It changes only spaces, line breaks and trailing commas, so the compiler reads the same tokens: the Clarity it produces is the same, byte for byte, and so are its warnings and errors, whose positions follow the tokens.

## Using it

```bash
lucidc fmt examples/Token.luc examples/Collectible.luc   # rewrites the files that change
lucidc fmt contracts                                     # the .luc files of a folder, at any depth
lucidc fmt                                               # the project of lucid.json
lucidc fmt --check                                       # writes nothing, fails if a file would change
lucidc fmt - < Token.luc                                 # standard input to standard output
```

- `lucidc fmt FILE.luc…` rewrites each file that changes in place, all at once (the new text is written beside the file with its permissions, then moved over it; a link is followed, and stays a link), and leaves the others untouched. It prints nothing when all goes well.
- A folder stands for the `.luc` files below it, at any depth, but those of hidden folders and of `node_modules`. `--exclude PATH` leaves out a file, or the files of a folder, written as on the command line, relative to the current folder; a `*` in it stands for any part of a name, and the option can be repeated: `lucidc fmt --check tests --exclude 'tests/*/invalid'`. It selects files; it changes nothing in the layout.
- Without a file, it formats the project of `lucid.json` (or of `--manifest PATH`): the sources of its `contracts`, and the files they import, and those that these import. The Clarity dependencies are not touched. A project that pins another version of the compiler (`"lucidc"` in the manifest) is refused, as by `lucidc build`: another version may lay out the sources otherwise.
- `--check` writes nothing. Each file that is not formatted is an error at the first line that would change, underlined to the end of that line, then the count; the exit status is 1. `--message-format json` gives these errors as JSON, like any diagnostic ([Diagnostics as JSON](project.md#diagnostics-as-json)), and the problem matcher of GitHub Actions reads them ([Annotations](project.md#annotations-in-github-actions)).
- `-` reads a source on standard input and writes it formatted on standard output, for an editor; with `--check`, the error names `<stdin>`.
- A file that the parser refuses is not formatted: `lucidc fmt` gives the errors that `lucidc` gives (each declaration that does not parse, since v0.14), goes on with the other files, and its exit status is 1.
- Before it writes anything, the formatter reads its own output again and checks that it holds the same tokens, a trailing comma aside, and the same comments in the same order, and that the parser accepts it. A file that fails this check is left as it is, with an error that says so: it would be a fault of `lucidc`, to report.

`--check` on the `Counter` of the first example below:

```text
$ lucidc fmt --check Counter.luc
Counter.luc:1:1: error: not formatted from this line on: `lucidc fmt` rewrites it
 1 | contract Counter{
   | ^^^^^^^^^^^^^^^^^
lucidc: error: 1 file is not formatted: `lucidc fmt` rewrites it
```

In continuous integration, after the build:

```yaml
- run: target/release/lucidc fmt --check
```

The repository of Lucid checks its own sources so, all but the programs that the compiler refuses on purpose and the reproductions, whose text is the test: `lucidc fmt --check examples corpus tests --exclude corpus/repro --exclude 'tests/*/invalid'` ([CONTRIBUTING.md](../CONTRIBUTING.md#verification)).

## What changes and what stays

The formatter keeps every token as it is written: names, numbers (`1_000_000`), strings, principals, parentheses (none is added or removed) and the `;` after an `if` or a `match` used as a statement. It keeps every comment, its text unchanged but for the spaces at the end of its lines, and the blank lines between declarations, imports, statements and `match` arms, at most one in a row. It decides everything else: indentation, spaces, line breaks, and the trailing comma of a list that it breaks over several lines, which it adds, or removes from a list that fits on one line. A `clarity` block is written as it is (below).

## The rules

Four spaces per level; a line holds at most 100 characters, unless it holds something that cannot break (a long name, string, principal or comment, an import of one item). One space around an infix operator, after a comma and a colon, and inside the braces of a tuple; none after a prefix operator, before a postfix one (`x?`, `x!`, `.f`, `[i]`, `(…)`) or inside angle brackets. `@allow(…)` stands on its own line, `@name("…")` before what it names.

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

**Blank lines.** One blank line is kept between two items, two or more become one; none stays after `{`, before `}`, at the start or at the end of the file.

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

**Blocks.** The body of a function always breaks, and so does a block that holds a statement (a `;` or a `return`): one statement per line. A block that holds only a value stays on one line when it fits, `if c { a } else { b }`, the arm of a `match` or the body of an asset block; the blocks of an `if` chain are all on one line, or all broken. `} else {` is written on the line of `}`.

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

**`match`** always breaks: one arm per line, each followed by a comma, a block arm too.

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

**Lists.** The parameters of a function, the arguments of a call, a list, a tuple, the fields of a struct, the items of an import and of `@allow(…)` stand on one line when they fit; otherwise one item per line, each followed by a comma, the closing bracket on the line of what opened the list. A trailing comma written in a list that fits is removed. When the last argument of a call is a tuple, a list, an `if`, a `match` or an asset block, it breaks alone if that is enough: `print({` … `})`.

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

**Operators.** A chain of operators of one precedence that does not fit breaks before each of them, the continuation indented one level; `x ?? return e` breaks before `??`. Nothing breaks after `=`. When the condition of an `if` breaks, `{` goes on its own line, so that the body does not stand at the indentation of the condition.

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

**Parentheses.** A parenthesis stays on one line when it fits. When it does not, or when it holds a comment on its own line or at the end of a line, it breaks like the arguments of a call: its content one level deeper, `)` on its own line at the indentation of the line that opened it; a chain of operators that is all it holds keeps its operators at the indentation of its first operand. After a parenthesis that a comment breaks, an operator follows `)`; so does the `{` of an `if` or a `match` whose condition starts with a parenthesis that breaks: `) && size == 20`, `) {`. The index of `a[i]` breaks the same way. A tuple, a list, an `if`, a `match` or an asset block between parentheses breaks alone, as the last argument of a call: `(match x {` … `})`.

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

**Types** stay on one line, but the fields of a `struct` or of the tuple of a `type` alias, and a return type that does not fit on the line `): Type {` once the parameters are broken: those break one field per line.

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

**Comments.** A comment on its own line stays on its own line, at the indentation of the code that follows it; before a `}`, at that of the code before it. A comment at the end of a line stays at the end of that line, after one space: aligned comments are not kept aligned. A block comment on the line of a token, before it, stays before it (`/* why */ x`). A `//` comment ends its line, so the list, the parenthesis or the expression that holds one breaks there. `///` comments are kept like the others, on their own line before what they document.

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

**`clarity` blocks** are written as they are, from `{` to `}`, the indentation of their lines included: their text goes into the published Clarity as written, so re-indenting it would change the contract. Only the line of `clarity {` follows the indentation of the contract; write the block at that indentation.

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
