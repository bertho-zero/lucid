# Documenting a contract: doc comments

A comment that starts with three slashes, `///`, documents the declaration that follows it: it is a doc comment. Its text is Markdown, as in Rust: the first paragraph is the summary, the paragraphs after it are the details, `[name]` links to a declaration, and two tags, `@param` and `@error`, come last. The compiler attaches each doc comment to its declaration and checks it with four warnings: `unused-doc` where it documents nothing, `doc-tag` for its form, `doc-reference` for the names its tags and links give, `doc-errors` for the list of the errors of a function, which it compares with the errors the function returns. By default, nothing of them goes into the produced Clarity, which is the same, byte for byte, with or without doc comments; the modes `summary` and `full` publish them as `;;` comments ([Doc comments in the published Clarity](#doc-comments-in-the-published-clarity)).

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

    /// The deposits, by depositor: a [Deposit] each.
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
    /// The [Deposit.since] height is kept, even when [amount] is the whole deposit.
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
- **Links.** `[name]`, or ``[`name`]``, names a declaration of the file (a function, a constant, a variable, a map, a token, a struct, a type alias, an interface, a definition of a `clarity` block by its Clarity name), a name it imports, the contract, a parameter of the documented function or method, or a member, `[Deposit.since]` for the field of a struct and `[feed.price]` for the method of an interface. A name is written in its Lucid spelling, as the declaration writes it, and an imported one by its name in this file. Brackets before a parenthesis or another bracket (`[text](https://…)`, `[text][ref]`), after a name (`balances[who]`), escaped (`\[`), around anything else than a name (`[1, 2]`), the box of a task (`- [x]`) and a code span (`` `xs[0]` ``) are not links.
- **The tags** come last. A tag starts a line, after spaces, and runs until a blank line or the next tag; the lines that follow it without a blank line continue it. Lucid has two:

```text
@param <name> <text>          in the doc of a function or of an interface method: one parameter,
                              by its name as the signature writes it, then what it is
@error <ERR_NAME> [<text>]    in the doc of a function: an error constant that the function
                              returns, by its name in the contract, then when it does
```

An error is described once, by the doc of its constant; `@error` without text refers to that reason, and its text, when present, says when the function returns it (`@error ERR_ZERO The amount is zero.`). The constant of an `@error` has the value `err(…)`, or is the name of such a constant (`const ERR_NONE = ERR_ZERO;`); it is declared in the contract, imported, or defined by a `clarity` block (`(define-constant ERR_X (err u1))`).

## The errors a function returns

The compiler computes the error constants that each function can return:

- the error of `require(c, ERR_X)` and of `x ?? return ERR_X`, `return ERR_X`, and `ERR_X` as the value of the function or of a branch of that value (`if c { ERR_X } else { ok(v) }`, an arm of a `match`), wherever they stand in the function (in a branch, a statement `match`, the body of an asset block);
- the errors of a function of the contract whose response it propagates or returns: `check(…)?`, `return check(…)`, `xs.fold(step, …)` returned or followed by `?`. `check(…) ?? return ERR_Y` returns `ERR_Y`, not the errors of `check`.

A constant counts under its own name: `const ERR_NONE = ERR_ZERO;` returned is `ERR_NONE`. The errors of native operations (`ft-transfer?` returns `err u1` to `err u3`) and of other contracts are no constants of the contract, and are left out. An exit whose error no constant names (a response rebuilt by a `match`, `err(e)`, a binding that holds a response, an `err(7)` written in place, a `clarity` block) leaves the set open: the function may return constants that the compiler does not see.

Writing the list is a choice: once the doc of a function lists one `@error`, the list must give every error constant that the function returns, and, when the set is not open, no other (`doc-errors`, below). A function without `@error` is not checked.

## Doc comments in the published Clarity

What the published Clarity holds of the doc comments is a setting of the project, `"doc_comments"` in [`lucid.json`](project.md#the-manifest-lucidjson), or `--doc-comments` for a contract compiled alone:

| Mode | The Clarity holds |
|---|---|
| `none`, the default | No comment: the Clarity is the same, byte for byte, as without doc comments |
| `summary` | The first paragraph of the doc of the contract and of each declaration that Clarity defines: the functions but the private ones, the constants (those imported from another file with the doc of their file), the variables, the maps, the tokens, the traits and their methods |
| `full` | Every line of these docs, the tags included, and the docs of the private functions |

`lucidc build --check` compiles with the mode of `lucid.json`, so that the published files are always the Clarity compiled now; `lucidc build` refuses `--doc-comments`. A struct, its fields and a type alias publish nothing: Clarity has no definition for them. Each line becomes `;; text` (`;;` for an empty one) directly above the definition, at its indentation; the doc of the contract stands on the first lines of the file, followed by a blank line:

```lucid doc-comments=full
/// A counter that only its deployer can raise.
contract Counter {
    /// The caller is not the deployer.
    const ERR_OWNER_ONLY = err(100);
    const OWNER = tx.sender;

    /// The current value.
    state count: uint = 0;

    /// Adds `step` to the [count].
    ///
    /// @param step How much to add.
    /// @error ERR_OWNER_ONLY The caller is not [OWNER].
    public fn raise(step: uint): Result<uint, uint> {
        require(tx.sender == OWNER, ERR_OWNER_ONLY);
        count += step;
        return ok(count);
    }
}
```

```clarity
;; A counter that only its deployer can raise.

;; The caller is not the deployer.
(define-constant ERR_OWNER_ONLY (err u100))

(define-constant OWNER tx-sender)

;; The current value.
(define-data-var count uint u0)

;; Adds `step` to the `count`.
;;
;; @param step; How much to add.
;;
;; @error ERR_OWNER_ONLY The caller is not `OWNER`.
(define-public (raise (step uint))
  (begin
    (asserts! (is-eq tx-sender OWNER) ERR_OWNER_ONLY)
    (var-set count (+ (var-get count) step))
    (ok (var-get count))))
```

| Lucid | Published Clarity |
|---|---|
| A link, `[get_balance]`, `[token_id]`, `[ERR_X]`, `[Quote]`, `[Quote.unit_price]`, `[coin]` | The name it publishes, between backticks: `` `get-balance` ``, `` `token-id` ``, `` `ERR_X` ``, `` `Quote` `` (a type stays as written), `` `Quote.unit-price` ``, `` `.clarity-coin` ``; a link that names nothing stays as written |
| `@param token_id text` | `@param token-id; text`, the form that Clarigen and the SIP-014 draft read; the lines that continue it are kept, and a blank line follows the parameters when another line comes after them |
| `@error ERR_X text` | `@error ERR_X text`, under the name that the constant publishes |
| A method of an interface | Its doc above it, inside `define-trait`, which is then written one method per line |
| A code span, a fenced block, any other line | As written |

The doc of the contract on the first lines and the `;;` lines directly above each `define-…` are where Clarigen's documentation generator reads them; it shows the `@param` lines as a table of parameters and the other lines as Markdown.

**What cannot be published is an error,** in the modes that publish it, at its position, the doc of an imported constant in its file: a deploy transaction carries printable ASCII only (a tab included), comments included, and two kinds of comments are directives for Clarinet, a line that starts with `#[` (an annotation, `;; #[allow(…)]`, which could silence a lint of the published contract) and a line that holds `@format-ignore` (a directive of its formatter):

```lucid error doc-comments=summary
/// A vault for µSTX.
contract Vault {
    map deposits: Map<principal, uint>;

    public fn deposit(amount: uint): Result<bool, uint> {
        deposits[tx.sender] = (deposits[tx.sender] ?? 0) + amount;
        return ok(true);
    }
}
```

```text
Vault.luc:1:17: error: `µ` cannot be published in the Clarity: a deploy transaction carries printable ASCII only, comments included; write it in ASCII, or publish no doc comments (`doc_comments`: `none`)
 1 | /// A vault for µSTX.
   |                 ^
```

**What it costs.** Each byte of a published contract, a comment included, costs one runtime unit and one byte of `read_length` at every call that loads the contract, and 11 runtime units and one byte of `write_length` once, at its deployment in the simnet ([Cost of the Clarity Coin transfer](verification.md#cost-of-the-clarity-coin-transfer)). Measured with Clarinet 4.2.0 on the Clarity Coin of the examples documented as in [tests/emission/ClarityCoin.luc](../tests/emission/ClarityCoin.luc), which `tests/emission.mjs` deploys in each mode and runs through the 17 SIP-010 scenarios of [Cost of the Clarity Coin transfer](verification.md#cost-of-the-clarity-coin-transfer): the same results, events and balances in the three modes, and on each call exactly one runtime unit and one byte of `read_length` more per byte of comment:

| Mode | Bytes | Transfer without memo, runtime units | The 17 calls |
|---|---:|---:|---:|
| `none` | 1,344 | 3,770 | — |
| `summary` | 1,743 (+399, +30 %) | 4,169 (+10.6 %) | +6.8 % to +22.5 % |
| `full` | 2,584 (+1,240, +92 %) | 5,010 (+32.9 %) | +21.0 % to +69.9 % |

## Warnings

Four warnings check doc comments. Like the other warnings ([Warnings](warnings.md)), they change nothing in the Clarity, `--deny-warnings` makes them blocking, and `@allow(unused-doc)`, `@allow(doc-tag)`, `@allow(doc-reference)` or `@allow(doc-errors)` silences them where the warnings of a declaration are silenced: before a function for its doc and its body, before a statement for that statement, before `contract` for the whole contract; in a file without `contract`, the `allow` field of `lucid.json` only.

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

**`doc-reference`: a tag or a link that names nothing.** Each name of a tag or a link is looked up, with the closest names when it names nothing:

```lucid
contract Vault {
    const ERR_ZERO = err(100);
    map balances: Map<principal, uint>;

    /// Adds `amount` to the balance of the caller; see [balance].
    ///
    /// @param amout The micro-STX to add.
    /// @error ERR_ZERO
    /// @error ERR_EMPTY The amount is zero.
    public fn deposit(amount: uint): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        balances[tx.sender] = (balances[tx.sender] ?? 0) + amount;
        return ok(true);
    }

    readonly fn balance_of(who: principal): uint {
        return balances[who] ?? 0;
    }
}
```

```text
Vault.luc:5:57: warning[doc-reference]: `[balance]` links to nothing: no declaration, import or parameter is named `balance`; did you mean `balances`? Brackets without a link are written `\[balance\]`, and code `` `balance` ``
 5 |     /// Adds `amount` to the balance of the caller; see [balance].
   |                                                         ^^^^^^^^^
Vault.luc:7:16: warning[doc-reference]: `@param amout` names no parameter of `deposit`: its parameter is `amount`; did you mean `amount`?
 7 |     /// @param amout The micro-STX to add.
   |                ^^^^^
Vault.luc:9:16: warning[doc-reference]: `@error ERR_EMPTY` names no constant of the contract; its error constants are `ERR_ZERO`
 9 |     /// @error ERR_EMPTY The amount is zero.
   |                ^^^^^^^^^
```

| Written | What `doc-reference` says |
|---|---|
| `@param` with a name that is not a parameter of the function or the method | Its parameters, and the closest one; or that it has none |
| `@param token-id`, the Clarity spelling of a parameter (or its `@name`) | The Lucid name, `token_id` |
| `@param amount` twice; `@param amount` without text; `@param` without a name | One line per parameter, with what it is |
| `@error` with a name that is no constant | The closest error constant, or the list of them when there are few |
| `@error LIMIT`, a constant whose value is not `err(…)` | An `@error` names an error constant |
| `@error ERR_OUT_OF_RANGE`, a constant imported `as ERR_RANGE` | The name of the import, `ERR_RANGE` |
| `@error ERR_X` twice; `@error` without a name | One line per error |
| `[name]` that names nothing | The closest name; `\[name\]` for brackets, `` `name` `` for code |
| `[get-balance]`, the Clarity spelling of a name | The Lucid name, `[get_balance]` |
| `[Quote.prise]`, a member that the struct or the interface does not have; `[tx.sender]`, a member of something else | Its fields or methods, and the closest one; `` `tx.sender` `` for code |

**`doc-errors`: the list of the errors of a function, against the errors it returns.** A constant that the function returns and the list leaves out is reported at the last `@error`, with the line where the function returns it, directly or through another function; a constant of the list that the function never returns is reported at its name, unless the set is open:

```lucid
contract Vault {
    /// The vault is paused.
    const ERR_PAUSED = err(100);
    /// The caller has no deposit.
    const ERR_NO_DEPOSIT = err(101);
    /// The caller is not the owner.
    const ERR_OWNER_ONLY = err(102);
    const OWNER = tx.sender;

    state paused: bool = false;
    map deposits: Map<principal, uint>;

    /// Pauses or resumes the vault.
    ///
    /// @param on Whether to pause.
    /// @error ERR_OWNER_ONLY
    public fn pause(on: bool): Result<bool, uint> {
        require(tx.sender == OWNER, ERR_OWNER_ONLY);
        paused = on;
        return ok(true);
    }

    /// Clears the deposit of the caller and returns its amount.
    ///
    /// @error ERR_NO_DEPOSIT The caller has no deposit.
    /// @error ERR_OWNER_ONLY
    public fn withdraw(): Result<uint, uint> {
        require(!paused, ERR_PAUSED);
        let amount = deposits[tx.sender] ?? return ERR_NO_DEPOSIT;
        deposits[tx.sender] = 0;
        return ok(amount);
    }
}
```

```text
Vault.luc:26:9: warning[doc-errors]: the doc of `withdraw` lists its errors but not `ERR_PAUSED`, which `withdraw` returns at line 28 (`require(!paused, ERR_PAUSED);`): add `@error ERR_PAUSED`
 26 |     /// @error ERR_OWNER_ONLY
    |         ^^^^^^
Vault.luc:26:16: warning[doc-errors]: `@error ERR_OWNER_ONLY`: `withdraw` never returns it, neither directly nor through the functions of the contract it calls; remove the line
 26 |     /// @error ERR_OWNER_ONLY
    |                ^^^^^^^^^^^^^^
```
