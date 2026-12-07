# Documenting a contract: doc comments

A comment that starts with three slashes, `///`, documents the declaration that follows it: it is a doc comment (since v0.13). Its text is Markdown, as in Rust: the first paragraph is the summary, the paragraphs after it are the details, and two tags, `@param` and `@error`, come last. The compiler attaches each doc comment to its declaration and checks its form with two warnings, `unused-doc` and `doc-tag`; it does not copy doc comments into the produced Clarity, which is the same, byte for byte, with or without them.

```lucid
/// A vault that holds STX for its depositors.
///
/// Each depositor can withdraw what it deposited, and nothing more.
contract Vault {
    /// The amount is zero.
    const ERR_ZERO = err(100);
    /// The caller has deposited less than the amount.
    const ERR_BALANCE = err(101);

    /// What a depositor holds, and since when.
    struct Deposit {
        /// The amount held, in µSTX.
        amount: uint,
        /// The Stacks block height of the first deposit.
        since: uint,
    }

    /// The deposits, by depositor.
    map deposits: Map<principal, Deposit>;

    /// Moves `amount` micro-STX from the caller into the vault.
    ///
    /// The height of the first deposit is kept.
    ///
    /// @param amount The micro-STX to deposit; more than zero.
    /// @error ERR_ZERO The amount is zero.
    public fn deposit(amount: uint): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        stx.transfer(amount, tx.sender, contract.self)?;
        let held = deposits[tx.sender] ?? { amount: 0, since: block.height };
        deposits[tx.sender] = { ...held, amount: held.amount + amount };
        return ok(true);
    }

    /// Sends `amount` micro-STX of its deposit back to the caller.
    ///
    /// @param amount The micro-STX to withdraw.
    /// @error ERR_BALANCE
    public fn withdraw(amount: uint): Result<bool, uint> {
        let caller = tx.sender;
        let held = deposits[caller] ?? return ERR_BALANCE;
        require(held.amount >= amount, ERR_BALANCE);
        deposits[caller] = { ...held, amount: held.amount - amount };
        return as contract with stx(amount) {
            stx.transfer(amount, contract.self, caller)?
        };
    }
}
```

## Where a doc comment goes

A doc comment is the `///` lines just before a declaration. Each line starts with `///`, after spaces only; its text is what follows `///`, without one space. Blank lines and ordinary `//` comments may stand between the lines, and the lines may stand before the attributes of the declaration, among them or after them (`@allow(…)`, `@name("…")`): the formatter keeps them where they are written ([Formatting](formatting.md)).

| Declaration | Takes a doc comment | Tags |
|---|---|---|
| `contract`, before the keyword (after the imports) | Yes: the doc of the contract | — |
| `public fn`, `readonly fn`, `private fn` | Yes | `@param`, `@error` |
| `const` | Yes; for an error constant `const ERR_X = err(…);`, the reason of the error | — |
| `state`, `map`, `fungible`, `nonfungible` | Yes | — |
| `struct`, and each of its fields | Yes | — |
| `type` (an alias) | Yes | — |
| `interface`, and each of its methods | Yes | `@param` on a method |
| In a file without `contract`: `struct`, `type`, `const` | Yes | — |
| `import`, a parameter, a field of a tuple type, a `clarity` block, a statement, the end of a block, of the contract or of the file | No: `unused-doc` | — |

`////` (four slashes or more) is an ordinary comment, a separator line, and so are `/* … */` and `//!`; `/** … */` before a declaration, and `//!` at the top of a file, get the warning `doc-tag`, since they are doc comments in other languages. A `///` comment after code on the same line documents nothing (`unused-doc`).

## What a doc comment holds

The text is Markdown (CommonMark):

- **The summary** is the first paragraph, up to the first blank `///` line or the first tag. Write it as one sentence that says what the declaration does or holds: "Moves …", "Returns …", "The deposits, by depositor.". The doc of an error constant is the reason of the error: "The amount is zero."
- **The details** are the paragraphs that follow, up to the tags. A fenced block of code (```` ``` ```` or `~~~`) is text: a line in it that starts with `@` or `#` is neither a tag nor a heading.
- **The tags** come last. A tag starts a line, after spaces, and runs until a blank line or the next tag; the lines that follow it without a blank line continue it. Lucid has two:

```text
@param <name> <text>          in the doc of a function or of an interface method: one parameter,
                              by its name as the signature writes it, then what it is
@error <ERR_NAME> [<text>]    in the doc of a function: an error constant that the function
                              returns, by its name in the contract, then when it does
```

An error is described once, by the doc of its constant; `@error` without text refers to that reason, and its text, when present, says when the function returns it (`@error ERR_ZERO The amount is zero.`).

## Warnings

Two warnings check doc comments. Like the other warnings ([Warnings](warnings.md)), they change nothing in the Clarity, `--deny-warnings` makes them blocking, and `@allow(unused-doc)` or `@allow(doc-tag)` silences them where the warnings of a declaration are silenced: before a function for its doc and its body, before a statement for that statement, before `contract` for the whole contract; in a file without `contract`, the `allow` field of `lucid.json` only.

**`unused-doc`: a doc comment that documents nothing.** Inside a function, before a statement or at the end of a block, write `//`:

```lucid
contract Vault {
    map balances: Map<principal, uint>;

    public fn deposit(amount: uint): Result<bool, uint> {
        /// Adds to the balance of the caller.
        balances[tx.sender] = (balances[tx.sender] ?? 0) + amount;
        return ok(true);
    }
}
```

```text
Vault.luc:5:9: warning[unused-doc]: this doc comment documents nothing: a `///` comment documents a declaration; inside a function, write `//`
 5 |         /// Adds to the balance of the caller.
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

The message says what to write instead: a parameter is documented by `@param` in the doc of its function, the field of a tuple type by a `struct`, whose fields take a doc comment, the contract by the doc comment just before `contract`, not before an import.

**`doc-tag`: a tag or a text that Lucid does not read as written.** The tags of other conventions are reported with the form that Lucid reads, and so are a separator after the name of a tag, a tag where it does not apply, a paragraph after the tags, and a section that a tag replaces:

```lucid
contract Coin {
    fungible coin: Token;

    /// @notice Mints `amount` for the caller.
    /// @param amount: The amount to mint.
    /// @return true
    public fn mint(amount: uint): Result<bool, uint> {
        return coin.mint(amount, tx.sender);
    }

    readonly fn balance_of(who: principal): uint {
        return coin.balance_of(who);
    }
}
```

```text
Coin.luc:4:9: warning[doc-tag]: `@notice` is not a Lucid doc tag: the first paragraph of a doc comment is its summary; remove `@notice`
 4 |     /// @notice Mints `amount` for the caller.
   |         ^^^^^^^
Coin.luc:5:22: warning[doc-tag]: `@param amount:`: write `@param amount text`, the name then the text, without `:`
 5 |     /// @param amount: The amount to mint.
   |                      ^
Coin.luc:6:9: warning[doc-tag]: `@return` is not a Lucid doc tag: say what the function returns in its summary ("Returns …"); the type is in the signature, and errors are written `@error ERR_NAME text`
 6 |     /// @return true
   |         ^^^^^^^
```

| Written | What `doc-tag` says to write |
|---|---|
| `@notice`, `@desc`, `@description`, `@summary`, `@brief` | Nothing: the first paragraph is the summary |
| `@dev`, `@details`, `@remarks` | Nothing: the paragraphs after the first one are the details |
| `@return`, `@returns`, `@post` | The summary says what the function returns; the type is in the signature; errors are `@error` |
| `@params`, `@param:`, `@arg`, `@argument` | `@param name text` |
| `@throws`, `@throw`, `@exception`, `@err`, `@errors`, `@custom:error` | `@error ERR_NAME text` |
| `@title`, `@author`, `@contract`, `@version` | The prose of the doc comment before `contract` |
| `@allow`, `@name`, `@abi` | The attribute, on its own line before the declaration, outside the doc comment |
| `@param name: text`, `@param name; text`, `@param name - text`, `@param name \| text` (and `@error`) | `@param name text` |
| Any other tag (`@custom:…`, `@inheritdoc`, `@deprecated`…) | One of the two tags, the closest one suggested |
| `@param` in the doc of anything but a function or an interface method; `@error` in the doc of anything but a function | Prose; the doc of an error constant is its reason |
| A paragraph after the tags | The paragraph before the first tag |
| `# Errors` in the doc of a function, `# Parameters` or `# Arguments` in the doc of a function or a method | One `@error` or `@param` line per entry |
| `/** … */` before a declaration, `//!` at the top of a file | `///` at the start of each line, before the declaration |
