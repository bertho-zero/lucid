# Documenting a contract

A comment of three slashes, `///`, documents the declaration that follows it: the compiler checks the names it gives and the errors it lists, `lucidc doc` writes the reference of the contract from it, and a project can publish it in the Clarity.

## Doc comments

The `///` lines just before a declaration are its doc comment, in Markdown. The first paragraph is the summary, one sentence that says what the declaration does or holds; the paragraphs after it are the details.

```lucid
/// A vault that holds STX for its depositors.
///
/// Each depositor can withdraw what it deposited, and nothing more.
contract Vault {
    /// The amount is zero.
    const ERR_ZERO = err(100);

    /// What a depositor holds, and since when.
    struct Deposit {
        /// The amount held, in micro-STX.
        amount: uint,
        /// The Stacks block height of the first deposit.
        since: uint,
    }

    /// The deposits, by depositor: a [Deposit] each.
    map deposits: Map<principal, Deposit>;

    /// Moves `amount` micro-STX from the caller into the vault.
    ///
    /// The height of the first deposit is kept.
    public fn deposit(amount: uint): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        stx.transfer(amount, tx.sender, contract.self)?;
        let held = deposits[tx.sender] ?? { amount: 0, since: block.height };
        deposits[tx.sender] = { ...held, amount: held.amount + amount };
        return ok(true);
    }
}
```

The contract takes a doc comment before `contract`, after the imports, and so do a function, a constant, a variable, a map, a token, a struct and each of its fields, a type alias, a trait and each of its methods. The doc of an error constant is the reason of the error. Blank lines and `//` comments may stand among the `///` lines, and so may the attributes of the declaration, `@allow(…)` and `@name("…")`.

Anywhere else, inside a function, before an import or a parameter, `///` documents nothing, and the compiler warns:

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

`unused-doc` is one of four warnings on doc comments, with `doc-tag`, `doc-reference` and `doc-errors` below. Each is silenced like any warning, with `@allow(…)` before the declaration or before `contract` ([Warnings](warnings.md)); in a file without `contract`, only the `allow` field of `lucid.json` silences them. `////` and `/* … */` are ordinary comments.

## Tags: `@param` and `@error`

Two tags come last, each at the start of a line. `@param name text` says what a parameter of a function or a trait method is. `@error ERR_NAME` names an error constant that the function returns, with the text, if any, saying when; without text, the doc of the constant gives the reason.

```lucid
contract Vault {
    /// The amount is zero.
    const ERR_ZERO = err(100);
    /// The caller has deposited less than the amount.
    const ERR_BALANCE = err(101);

    map deposits: Map<principal, uint>;

    /// Sends `amount` micro-STX of its deposit back to the caller.
    ///
    /// @param amount The micro-STX to withdraw; more than zero.
    /// @error ERR_ZERO
    /// @error ERR_BALANCE The deposit of the caller is smaller than [amount].
    public fn withdraw(amount: uint): Result<bool, uint> {
        let caller = tx.sender;
        require(amount > 0, ERR_ZERO);
        let held = deposits[caller] ?? 0;
        require(held >= amount, ERR_BALANCE);
        deposits[caller] = held - amount;
        return as contract with stx(amount) { stx.transfer(amount, contract.self, caller)? };
    }
}
```

A tag runs until a blank line or the next tag. Inside a fenced block of code, a line that starts with `@` is text, not a tag.

The tags of other conventions are reported, with the form that Lucid reads (`doc-tag`): `@notice` and `@dev` are the summary and the details, `@return` is said in the summary, `@throws` and `@custom:error` are `@error`, and `@title` and `@author` belong to the doc of the contract. A `:` after the name of a parameter is reported too:

```lucid
contract Coin {
    token coin: Fungible;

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

`/** … */` before a declaration and `//!` at the top of a file, the doc comments of other languages, are reported by `doc-tag` as well.

## Links

`[name]` links to a declaration of the file, a name it imports, a parameter of the documented function, or a member: `[Deposit.since]` for the field of a struct, `[feed.price]` for the method of a trait. A name is written in its Lucid spelling. Brackets right after a name (`balances[who]`), escaped (`\[`), around anything but a name (`[1, 2]`), or in a code span are text.

The compiler looks up each link and each name of a tag, and reports the ones that name nothing, with the close name (`doc-reference`):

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

## The errors a function returns

Listing the errors is a choice. Once the doc of a function lists one `@error`, the list must give every error constant that the function returns, and no other; the compiler compares them (`doc-errors`). A function without `@error` is not checked.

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

A function returns the error of each `require`, `?? return` and `return`, and of each branch of its value, wherever they stand; it also returns the errors of a function of the contract, or of a module that it imports, whose response it passes on with `?` or returns. The list of a function of a module is compared in the module, where it is checked alone ([Checking without writing](project.md#checking-without-writing)), and only the `allow` of `lucid.json` silences that warning. The errors of native operations, such as the codes of `stx.transfer`, and of other contracts are not constants of the contract, and are left out. An exit whose error no constant names, such as `err(7)` written in place or a response rebuilt by a `match`, leaves the list open: then only the constants it leaves out are reported.

The reference of the contract and the hover of an editor show these errors for each function, with their values ([The reference of a contract](#the-reference-of-a-contract)).

## Doc comments in the published Clarity

By default, doc comments stay out of the Clarity, which is the same, byte for byte, with or without them. A project can publish them as `;;` comments with `"doc_comments"` in [`lucid.json`](project.md#the-manifest), and a contract compiled alone with `--doc-comments`:

| Mode | The Clarity holds |
|---|---|
| `none`, the default | No comment |
| `summary` | The summary of the contract and of each declaration that Clarity defines, but the private functions |
| `full` | Every line of these docs, the tags included, and the docs of the private functions |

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

A link becomes the name it publishes, between backticks, and `@param step text` becomes `@param step; text`, where Clarigen's documentation generator reads it. A struct and a type alias publish nothing, since Clarity has no definition for them.

A published comment is paid for at every call. Each byte of a contract, comments included, costs one runtime unit and one byte read at every call that loads it: on the documented Clarity Coin, `summary` makes a transfer cost 10.6 % more, and `full` 32.9 % ([measured](verification.md#doc-comments-in-the-published-clarity)).

A deploy transaction carries printable ASCII only, comments included, and Clarinet reads a comment line that starts with `#[` or holds `@format-ignore` as a directive. In the modes that publish them, such lines are errors, at their position:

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

## The reference of a contract

`lucidc doc` writes the reference of the contracts of a project in Markdown: the doc of each contract, its public and read-only functions with their signatures in Lucid and in Clarity, their parameters and the errors they return, the catalogue of its errors, its storage, the traits it defines and the types its signatures name.

```bash
lucidc doc                     # the contracts of lucid.json, on standard output
lucidc doc -o REFERENCE.md     # into a file
lucidc doc src/Vault.luc       # one contract, as lucidc FILE.luc compiles it
lucidc doc src/lib/Math.luc    # a module: its functions and its constants
```

The reference of a [module](imports.md#modules) gives its functions, with their signatures and doc comments, and its constants; as JSON, it stands in `modules`. The reference of a contract leaves out the functions that it copies from a module, which are private.

```lucid
/// A vault that holds STX for its depositors.
contract Vault {
    /// The amount is zero.
    const ERR_ZERO = err(100);
    /// The caller has deposited less than the amount.
    const ERR_BALANCE = err(101);

    /// The micro-STX held, by depositor.
    map deposits: Map<principal, uint>;

    /// Sends `amount` micro-STX of its deposit back to the caller.
    ///
    /// @param amount The micro-STX to withdraw.
    /// @error ERR_ZERO
    /// @error ERR_BALANCE The deposit is smaller than [amount].
    public fn withdraw(amount: uint): Result<bool, uint> {
        let caller = tx.sender;
        require(amount > 0, ERR_ZERO);
        let held = deposits[caller] ?? 0;
        require(held >= amount, ERR_BALANCE);
        deposits[caller] = held - amount;
        return as contract with stx(amount) { stx.transfer(amount, contract.self, caller)? };
    }

    /// What `who` holds in the vault; see [deposits].
    readonly fn balance(who: principal): uint {
        return deposits[who] ?? 0;
    }
}
```

```markdown
# vault

A vault that holds STX for its depositors.

`contract Vault` in `Vault.luc`.

## Public functions

### `withdraw`

`public fn withdraw(amount: uint): Result<bool, uint>`

Clarity: `(withdraw (amount uint))` → `(response bool uint)`

Sends `amount` micro-STX of its deposit back to the caller.

Parameters:

- `amount`: The micro-STX to withdraw.

Errors:

- `ERR_ZERO`, `(err u100)`: The amount is zero.
- `ERR_BALANCE`, `(err u101)`: The deposit is smaller than `amount`.

## Read-only functions

### `balance`

`readonly fn balance(who: principal): uint`

Clarity: `(balance (who principal))` → `uint`

What `who` holds in the vault; see [`deposits`](#maps).

## Errors

| Error | Value | Meaning | Returned by |
|---|---|---|---|
| `ERR_ZERO` | `(err u100)`, `err(100)` | The amount is zero. | [`withdraw`](#withdraw) |
| `ERR_BALANCE` | `(err u101)`, `err(101)` | The caller has deposited less than the amount. | [`withdraw`](#withdraw) |

The errors of native operations, such as the codes of `stx.transfer`, and of other contracts are not constants of this contract.

## Maps

| Map | Key | Value | Description |
|---|---|---|---|
| `deposits` | `principal` | `uint` | The micro-STX held, by depositor. |
```

Each error of a function comes with its value and the text of its `@error`, or else the summary of the constant. The catalogue lists every error constant of the contract by value, so that an error seen in an explorer, `(err u101)`, leads to its constant and to the functions that return it. A link of a doc leads to the item it names. Private functions, test files and Clarity dependencies are left out.

A Clarity contract that writes its errors as bare codes is converted by `lucidc import` into constants that hold an integer, `const ERR_NOT_FOUND = 404;`, returned as `err(ERR_NOT_FOUND)`. The reference lists such a constant among the errors of the function, with its value, `(err u404)`; for `doc-errors`, the exit `err(ERR_NOT_FOUND)` is an error that no constant names, as `err(7)` is.

The contracts are compiled as `lucidc check` compiles them, Clarinet apart: a contract that does not compile gives its errors and no reference. `--contract NAME` keeps one contract of the project. `--message-format json` writes the reference as one JSON object on standard output, `{"schema":1,"type":"doc",…}`, with one entry per contract in `contracts`:

| Key | Content |
|---|---|
| `name`, `contract`, `file` | The deployment name, the name of the `contract` block and its source |
| `converted_from` | The deployed contract that a conversion names on its first line, or `null` |
| `doc` | The doc comment read: `summary`, `details`, and the text of each `@param` and `@error` by name (`params`, `errors`) |
| `implements`, `init` | The traits implemented, and whether the contract runs code at deployment |
| `functions` | `name`, `clarity`, `access`, `signature`, `args`, `result`, `published` (the type published when it is another one), `doc`, `errors` (`constants`, and `complete`, false when an error is named by no constant), `clarity_block` |
| `errors` | The catalogue: `name`, `clarity`, `value` (`lucid` and `clarity`), `code`, `doc`, `from`, `copied_with`, `returned_by` |
| `constants`, `variables`, `maps`, `tokens`, `traits`, `types` | The other items, with their names, their types and their docs |

A type is given as the interface writes it (`abi`), in Lucid (`lucid`) and in Clarity (`clarity`).
