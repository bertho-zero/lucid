# Warnings

A warning flags code that compiles and that Clarity accepts, but that often hides a mistake. This page lists the twenty warnings of Lucid, then how to make them blocking, how to silence one on purpose, and the lints of Clarinet that Lucid relays.

Warnings are written to standard error once Clarinet has validated the contract. They take the format of errors, with `warning[name]:` where an error has `error:` ([Error messages](project.md#error-messages)). The compilation succeeds, and the Clarity is the same with or without warnings. When a compilation fails, its warnings follow its errors. They are computed whatever the errors, except `deep-nesting`, which needs the produced Clarity.

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    public fn withdraw(amount: uint): Result<bool, uint> {
        require(amount > 0, err(1));
        let balance = balances[tx.sender]!;
        balances[tx.sender] = 0;
        return as contract with stx(amount) {
            // Meant to pay the caller.
            stx.transfer(amount, contract.self, tx.sender)?
        };
    }
}
-->
```text
Vault.luc:6:13: warning[unused-binding]: `balance` is never read; to ignore the value on purpose, write `_balance` or `_`
 6 |         let balance = balances[tx.sender]!;
   |             ^^^^^^^
Vault.luc:6:23: warning[unwrap-panic]: `!` aborts the transaction without an error code if the value is none or err(…): the caller will not know why. Prefer `?? return err(…)`, `?` or `match`; if the failure is impossible, say so with `@allow(unwrap-panic)`
 6 |         let balance = balances[tx.sender]!;
   |                       ^^^^^^^^^^^^^^^^^^^^
Vault.luc:10:49: warning[sender-in-as-contract]: in the body of `as contract`, tx.sender is the contract itself, not the caller. For the caller, bind it before the block (`let caller = tx.sender;`); for the contract, write contract.self
 10 |             stx.transfer(amount, contract.self, tx.sender)?
    |                                                 ^^^^^^^^^
```

## The twenty warnings

Each warning has a stable name, which `@allow(…)` and the `allow` field of `lucid.json` take.

### `unwrap-panic`

`x!` aborts the transaction when `x` is `none` or `err(…)`, with no error code that the caller can read. So does `r.err()!` on `ok(…)`.

Not flagged: `x ?? default`, `x ?? return e`, `x?` and `match`. Nor `x!` on a response whose error type is `none`, such as the result of a function that returns no `err` (`sbtc_token.get_balance(who)`, a private function that only returns `ok(…)`): it cannot abort on that side.

### `sender-in-as-contract`

`tx.sender` or `contract.caller` read in the body of an `as contract`, where both are the contract itself. A withdrawal `stx.transfer(amount, contract.self, tx.sender)` there pays the contract back.

Not flagged: the caller bound before the block (`let caller = tx.sender;`), `contract.self`, the allocations, which are evaluated before the sender changes, and `restrict assets`, which does not change the sender.

### `all-assets-unsafe`

The allocation `all_assets_unsafe`, which removes every limit on the assets that leave the block.

Not flagged: allocations listed one by one, and a block without allocation.

### `unused-binding`

A `let`, or a binder of `match` or `if let`, that nothing reads. To ignore a value on purpose, prefix its name with `_` rather than write `@allow`: `let _receipt = …;`, `err(_) => false` ([The `_` prefix](naming.md#the-_-prefix-a-binding-ignored-on-purpose); `_receipt` is published `receipt_`).

Not flagged: a name prefixed with `_`, `_` alone, a parameter of any function, and a binding read in a `clarity` block.

### `unused-private`

A `private` function that nothing in the contract calls.

Not flagged: a function called by another one, by a constant or an initial value, given to `map`, `filter` or `fold` (`xs.map(double)`), or named in a `clarity` block; `public` and `readonly` functions.

### `allocation-id-type`

The identifiers of an allocation `nft(token, ids)`, or `nft(contract.self, "name", ids)`, whose type is not that of the token: `nft(art, [1, 2])` on a `Token<uint>` is a list of `int`. Clarity accepts it, but it matches no token. The allocation then authorises nothing, and the block returns `err(…)` at the first outflow.

Not flagged: identifiers of the token's type (`[1u, 2u]`), an empty list, `"*"`, and the token of another contract, whose type is not known.

It is a warning and not an error because Clarity accepts identifiers of any type here, and the type checker refuses nothing that Clarinet accepts. A literal is a `uint` only where its position requires one, so `[1, 2]` stays a list of `int`. The message says what to write, and `--deny-warnings` makes it blocking.

### `unchecked-responses`

A statement whose value is a list of responses that nothing handles: `amounts.map(pay);` when `pay` returns a `Result`. Clarity refuses a response left in the middle of a block, but not a list of them, so the failure of one element would go unnoticed.

Not flagged: the list reduced then handled (`amounts.map(pay).fold(first_error, ok(true))?`), returned, or bound by `let` (`let _ = …;` ignores it on purpose); a list of other values.

### `unchecked-insert`

A statement `m.insert(k, v);` on a map of the contract, declared in Lucid or in a `clarity` block. `map-insert` writes nothing when the key exists, and then returns `false`, which nothing reads. The message gives the spelling for each intent: `m[k] = v;`, `require(m.insert(k, v), ERR)` or `let _ = m.insert(k, v);`.

Not flagged: the result required, bound (`let _ = …;`), returned or combined; `m[k] = v;` and `m.set(k, v);`, which always write; `m.delete(k);`, after which the entry is absent in every case.

### `fold-order`

`xs.fold(f, initial)` when `f` seems written for a `reduce`, which passes the accumulator first. Clarity passes the element first. Flagged:

- a function of the contract whose reversed parameter order also type-checks, and whose first parameter has an accumulator name (`acc`, `accum`, `accumulator`, `total`, `sum`, `carry`, `memo`, `prev`, `previous`, `prior`, `running`, `agg`) or whose second parameter has an element name (`x`, `item`, `element`, `elem`, `el`, `entry`, `current`, `cur`), ignoring case and a leading `_`;
- a native function that is not commutative: `` clarity::`-` ``, `` clarity::`/` ``, `clarity::mod`, `clarity::pow`, `clarity::bit_shift_left`, `clarity::bit_shift_right`.

The message gives the declaration in Clarity's order, or the function to write.

Not flagged: `(n, acc)`, `(a, b)`, `(result, prior)`, `(byte, acc)`, which follow Clarity's order or say nothing; an accumulator named `acc` whose type forbids the swap; a commutative native function (`+`, `*`, `and`, `or`…).

### `unreadable-height`

A block read at a height that Clarity never reads, whose result is always `none`. Clarity reads only the Stacks blocks before the current one, and the Bitcoin blocks up to the current one. Flagged: `block.info(block.height)` (any property), `block.tenure_info(block.height)`, `block.height` plus a literal (`block.height + 1`, `0 + block.height`), and `block.burn_info(block.burn_height + k)` with a literal `k` above 0. Directly or through a `let`: `let now = block.height; block.info(now).time`.

Not flagged: `block.info(block.height - 1)`; `block.burn_info(block.burn_height)`, as the current Bitcoin block is readable; a parameter, a state variable or a constant (`const START = block.height;` is the height of the deployment); a height computed otherwise (`block.height - n`).

### `height-domain`

A height of another kind than the one the function takes:

- `block.tenure_height` or `block.burn_height` given to `block.info` or `block.tenure_info`, which take a Stacks block height. `block.tenure_info(h)` is the tenure of block `h`, not tenure number `h`.
- `block.height` or `block.tenure_height` given to `block.burn_info`, which takes a Bitcoin block height.

In simnet, the three heights advance together and a test does not reveal the mistake. On mainnet, they diverge.

Not flagged: the right kind (`block.tenure_info(block.height - 1)`), a parameter, a height computed otherwise (`block.burn_height - start + offset`, which may be a deliberate conversion).

Both warnings on heights read only the height that the source states: a member of `block`, alone or plus or minus an integer literal, written in place or bound by a `let`. So they report nothing that could be intended. Both mistakes were found in mainnet contracts: 52 read the time of the current block, which is always `none` (often hidden by a default of 0), and two pass `tenure-height` to `get-tenure-info?` ([Blocks read at a height](stdlib.md#what-can-be-read)).

<!-- lucid program Feed.luc
contract Feed {
    readonly fn age(): uint {
        let now = block.info(block.height).time ?? 0;
        return block.time - now;
    }
    readonly fn seed(): Buff<32>? {
        return block.tenure_info(block.tenure_height).vrf_seed;
    }
}
-->
```text
Feed.luc:3:30: warning[unreadable-height]: `block.info(block.height).time` is always none: Clarity reads only the blocks before the current one, whose heights are below `block.height`. The time of the current block is `block.time`; the last readable block is `block.height - 1`
 3 |         let now = block.info(block.height).time ?? 0;
   |                              ^^^^^^^^^^^^
Feed.luc:7:34: warning[height-domain]: `block.tenure_height` is a tenure count, but `block.tenure_info(height)` takes a Stacks block height, such as `block.height - 1`. The two differ on mainnet, where a tenure holds several blocks
 7 |         return block.tenure_info(block.tenure_height).vrf_seed;
   |                                  ^^^^^^^^^^^^^^^^^^^
```

### `deep-nesting`

A function whose Clarity nests deeper than the simnet of Clarinet 4.2.0 deploys in a function body: 41 lists around a name, a number, a bool or `none`, 40 around a buffer or a standard principal, 39 around a string or a contract principal, the `define` counting as 1. The simnet refuses the contract (`Failed to deserialize vm.Value`), while `clarinet check` and a Stacks node accept up to 132 lists. The warning stands where the first list goes too deep.

Not flagged: a function within the limit; the terminal guards that S1 would nest, which the compiler lowers flat instead ([Depth](control-flow.md#depth-of-the-produced-clarity)); constants and initial values, which the simnet does not store that way. Beyond 132 lists, it is an error.

It is a warning because the contract is valid: only its tests in the simnet cannot run. The limit belongs to the simnet, a WebAssembly build of Clarinet. `clarinet check`, `clarinet console` and a Stacks node do not have it. The warning gives the position, which the error of the simnet does not:

<!-- lucid program DeepNesting.luc
contract DeepNesting {
    state count: uint = 0;

    // Nineteen nested ifs: 42 lists deep in the Clarity of `numbers`.
    public fn numbers(a: uint): Result<uint, uint> {
        if a > 1 {
        if a > 2 {
        if a > 3 {
        if a > 4 {
        if a > 5 {
        if a > 6 {
        if a > 7 {
        if a > 8 {
        if a > 9 {
        if a > 10 {
        if a > 11 {
        if a > 12 {
        if a > 13 {
        if a > 14 {
        if a > 15 {
        if a > 16 {
        if a > 17 {
        if a > 18 {
        if a > 19 {
            count += 1;
        } } } } } } } } } } } } } } } } } } }
        return ok(count);
    }
}
-->
```text
DeepNesting.luc:25:13: warning[deep-nesting]: the Clarity of `numbers` nests 42 lists deep here, beyond the 41 that the simnet of Clarinet 4.2.0 deploys in a function body (`Failed to deserialize vm.Value`); `clarinet check` and a Stacks node accept 132. To test the contract in the simnet, move part of the body into a private function
 25 |             count += 1;
    |             ^^^^^
```

It is computed on the Clarity, after the lowering. So `@allow(deep-nesting)` goes before the function or before `contract`, not before a statement.

### `unchecked-sender`

A token of the contract moved or burned from a parameter of a public function, with no check of the caller before it. For example `coin.transfer(amount, sender, recipient)` or `art.burn(id, owner)`, where `sender` or `owner` is a parameter, a `let` that holds it or the content of an optional parameter, directly or through a private function or a `map`, `filter` or `fold`.

`stx.transfer` refuses a sender other than `tx.sender`, but `ft-transfer?`, `nft-transfer?`, `ft-burn?` and `nft-burn?` move the tokens of whatever principal they are given (checked in simnet). The SIP-010 template of StxScript has this hole. A transfer that does not check its sender lets anyone move anyone's tokens:

```lucid
contract Token {
    fungible coin: Token;

    public fn mint(amount: uint): Result<bool, uint> {
        return coin.mint(amount, tx.sender);
    }

    // SIP-010 sends from `sender`, which nothing compares with the caller.
    public fn transfer(amount: uint, sender: principal, recipient: principal): Result<bool, uint> {
        coin.transfer(amount, sender, recipient)?;
        return ok(true);
    }
}
```

```text
Token.luc:10:31: warning[unchecked-sender]: `sender` is a parameter of `transfer`; `coin.transfer(amount, sender, recipient)` moves tokens out of it without checking that it is the caller. Unlike `stx.transfer`, a token transfer or burn does not require its sender to be `tx.sender`: anyone can call `transfer` with the principal of another holder. Check it first, `require(tx.sender == sender, ERR_NOT_OWNER);`, or restrict the caller to a role, `require(contract.caller == ADMIN, ERR_NOT_ADMIN);`; if another check authorises the call, say so with `@allow(unchecked-sender)`
 10 |         coin.transfer(amount, sender, recipient)?;
    |                               ^^^^^^
```

Who may move the tokens is the token's decision: the holder, an allowance, an escrow, a controller or an admin are all legitimate. The warning looks only for a transfer or a burn that no check of the caller guards, whatever the form of the check:

- **A check comes before the operation, on its path:** `require(c, e)`, the test of a statement `if` one of whose branches returns, the test of an `if`, `if let` or `match` around the operation, or the operand of `?`, `?? return` or `!` in an earlier statement. A payment, a transfer, a burn or a mint is no check, even when it names both principals. Each operand of `&&` is a check of its own; an operand of `||` is not.
- **A check of the caller names `tx.sender` or `contract.caller`**, a `let` of one of them, or a value computed from them and from no parameter (`let admin = admins[contract.caller] ?? false;`, and the binders of an `if let` or a `match` on it). It may also call a function of the contract whose body reads one, outside `as contract`, where both are the contract.
- **It covers the parameters that it names**, or a binding of them: `require(tx.sender == sender, …)`, `require(tx.sender == sender || contract.caller == sender, …)`, `if sender != tx.sender { return … }`, an allowance read at `{ owner: sender, spender: tx.sender }`, a private function that checks it. `require(tx.sender == recipient, …)` before moving the tokens of `sender` is still reported: checking the wrong parameter is almost always a typo.
- **A check of the caller that names no parameter is a role check**, and covers them all: `require(contract.caller == CONTROLLER, …)`, the caller compared with a constant or a data variable by `==` or `!=`, `admins[contract.caller] ?? false`, `is_admin()`, `require(contract.caller == CONTROLLER && amount > 0, …)`, or `authorize()?` when `authorize` checks the caller. In a condition, a read of another contract that names the caller is a role check too (`require(dao.is_extension(contract.caller), …)`). Once the contract restricts its caller to a principal or a role, which holders that caller may touch is the contract's decision. So an owner check (`require(tx.sender == OWNER, …)` before `coin.transfer(amount, holder, …)`) is silent.
- **Where it cannot tell, it reports.** A condition that names a parameter checks that parameter only: `contract.caller == CONTROLLER || amount > 0` covers `amount`. A field of a parameter (`args.owner`) names the parameter. A value computed from a parameter, even with the caller (`let o = owners[id] ?? return …;` then `require(tx.sender == o, …)`), is neither a sender nor a role, so comparing the caller with it covers nothing. In the operand of `?`, `?? return` or `!`, a call of another contract restricts nobody, even when it is given the caller (`vault.deposit(tx.sender)?;`). It still covers a parameter that it names with the caller.
- **A private function is followed.** It is summarised once, by the parameters that reach a sender with no check in its body; a role check there covers them all. The public function that passes one of its own parameters is reported at the argument, with the chain (`given to `move` (line 30), which moves tokens out of it with `art.transfer(id, sender, recipient)` (line 31)…`). The helper of [Collectible.luc](../examples/Collectible.luc), called after `require(contract.caller == sender, SENDER_ONLY)`, stays silent.

Not flagged: a sender that is not a parameter (`tx.sender`, `contract.self`, a constant, a value read from storage, a field of a parameter), and the token of another contract.

Not followed: a field of a parameter as a sender (`quote.seller`, which `settle_sale` of Collectible checks against storage), a value computed from a parameter as a sender, a `clarity` block, and a check written after the operation. In a public function, an `err` then rolls the transfer back, but the warning asks for the check first.

`@allow(unchecked-sender)` is for an authorisation that names no caller: a holder who signed, or who opened its tokens to anyone; a lapsed pass that anyone may burn.

### `unused-import`

A name imported that the file never uses: a struct, a type alias or a constant of a file, a contract imported by name, a trait. It stands at the name in the import, in a contract as in a file without `contract`.

Not flagged: a trait named only by `implements` or by `<Alias>` in a `clarity` block. A constant used only by another imported constant counts as unused, though it is copied anyway ([Imports](contracts.md#imports)).

### `unused-doc`

A `///` doc comment that documents no declaration: in a function body, at the end of a block, after code on the same line, before an import, a parameter, a field of a tuple type or a `clarity` block, or at the end of the contract or of the file. The message says where the text belongs.

Not flagged: a doc comment before a declaration, among its attributes, before a field of a struct or a method of an interface ([Documenting a contract](documentation.md)); `////`, `//` and `/* … */` comments.

### `doc-tag`

A doc comment whose tags or text Lucid does not read as written:

- a tag of another convention (`@notice`, `@dev`, `@returns`, `@desc`, `@params`, `@throws`…), with the form to write;
- `@param` outside the doc of a function or of an interface method, `@error` outside the doc of a function;
- a separator after the name of a tag (`@param amount: text`);
- a paragraph after the tags, or a `# Errors`, `# Parameters` or `# Arguments` section;
- `/** … */` before a declaration, `//!` at the top of a file.

Not flagged: `@param name text` and `@error ERR_NAME text` where they apply, after the prose; a line of a fenced block of code; `/** … */` elsewhere.

### `doc-reference`

A tag or a link of a doc comment that names nothing:

- `@param` with a name that is not a parameter of the function or of the interface method, twice, without text or without a name. The message gives the parameters and the closest one, and the Lucid spelling for a Clarity one such as `token-id`.
- `@error` with a name that is no constant, a constant whose value is not `err(…)`, an imported constant under its name in its file, twice or without a name.
- `[name]` that names nothing, a missing member `[Quote.prise]`, a member of what is neither a struct nor an interface, the Clarity spelling of a name.

Not flagged: the names of the file (declarations, the contract, imports by their local name, definitions of a `clarity` block), the parameters of the documented function, `Struct.field`, `interface.method`; a constant whose value is another error constant; brackets that are no link (`[text](url)`, `xs[i]`, `\[`, `[1, 2]`, a code span).

### `doc-errors`

Once the doc of a function lists one `@error`, the list is compared with the error constants that the function returns ([The errors a function returns](documentation.md#the-errors-a-function-returns)). Flagged:

- a constant that the function returns and that the list leaves out, reported at the last `@error` with the line of the exit. The function returns a constant through `require`, `?? return`, `return`, the branches of its value, or a function of the contract whose response it propagates or returns (`check(…)?`).
- a constant of the list that the function never returns.

Not flagged: a function without `@error`; the errors of native operations and of other contracts, which are no constants. When the function may return an error that no constant names (`err(e)` rebuilt by a `match`, a binding that holds a response), the list is only checked for what it leaves out.

### `xor-power`

`a ^ b` whose left operand is the literal `2` or `10`, or whose two operands are literals. `^` is an exclusive or, as in Rust, Solidity and JavaScript: `10 ^ 6` is 12, not a million (Slither's `incorrect-exp`). The message gives the power, `10 ** 6`.

Not flagged: a mask or a name on the left (`flags ^ 255`, `x ^ y`), another literal on the left with a name on the right (`7 ^ x`), `**`.

### `unused-allow`

An `@allow(name)` before a statement, a function, an import or `contract` that silences no warning where it is written: `` `@allow(unwrap-panic)` silences no warning where it is written: remove it ``. An `@allow` left behind after a fix would later silence a new warning without review; Rust's `#[expect]` works the same way. When several `@allow` name a warning, the closest silences it. So the `@allow` of a function that the `@allow` of a statement replaces everywhere is reported. `@allow(unused-allow)` keeps an `@allow` on purpose.

Not flagged: the `allow` field of `lucid.json`, a setting of the project that not every contract needs.

## Making warnings blocking

`--deny-warnings`, on `lucidc FILE.luc` as on `lucidc build`, fails the compilation when a warning remains. Nothing is written, and the active generation of a project stays. `"deny_warnings": true` in `lucid.json` does the same for the whole project; the spelling `"denyWarnings"` is refused. A compilation that an error already refuses writes its warnings without this refusal.

```text
$ lucidc Vault.luc -o vault.clar --deny-warnings
…
lucidc: error: compilation refused: 3 warnings with --deny-warnings; fix them, or silence an intended warning with `@allow(name)`
```

## Silencing an intended warning

`@allow(name)` silences a warning where it is written:

- before a statement, for that statement and its blocks;
- before a function, for that function;
- before an import, for that import, which only `unused-import` concerns;
- before `contract`, for the whole contract, its imports included.

A warning carried by a declaration outside a function (a variable, a map, a struct…) is silenced before `contract`. When several `@allow` apply, the closest one silences the warning. `@allow` takes several names, can be repeated, and combines with `@name("…")` in any order. A name that is not a warning is an error, and so is an `@allow` before another kind of declaration: a typo cannot silently disable a check.

```lucid fragment
public fn approve(id: uint): Result<bool, uint> {
    // Unknown proposal: unwrap-panic of the original.
    @allow(unwrap-panic)
    let proposal = proposals[id]!;
    …
}
```

**For the whole project.** `"allow": ["name", …]` in `lucid.json` is worth an `@allow(name)` before each `contract`, without `unused-allow`. `deny_warnings` does not block on a warning allowed this way, and still blocks on the others. It suits a project that keeps, for example, private functions called only from a `clarity` block of another tool: `"allow": ["unused-private"]`. An unknown name is an error of the manifest: `` lucid.json: unknown warning `unused_private` in `allow`; close name: unused-private; warnings: unwrap-panic, … ``. A removed warning gives the reason, in `allow` as in `@allow(…)`: `` unknown warning `non-camel-case` in `allow` (removed in 0.11: names are written in snake_case) ``.

Silencing is always written in the sources of the project. No option disables a warning from the command line, and a contract compiled alone has only its own `@allow`.

```lucid fragment
// An approved proposal acts on behalf of the DAO, without asset limits: that is its role.
@allow(all-assets-unsafe)
public fn execute(proposal: Trait<ProposalTrait>, sender: principal): Result<bool, uint> {
    …
    return as contract with all_assets_unsafe { proposal.execute(sender)? };
}

@allow(unwrap-panic, unused-private)
contract Legacy { … }
```

## Lints of Clarinet

Lucid relays some of the lints that Clarinet finds in the produced Clarity, as warnings named `clarinet:<lint>`. They come among the warnings of Lucid, in the order of the source, at the Lucid that produced them:

```lucid
contract Lint {
    const UNUSED = 5u;

    readonly fn f(x: uint): uint {
        return x + 0;
    }
}
```

```text
Lint.luc:2:11: warning[clarinet:unused_const]: constant `UNUSED` is never used
 2 |     const UNUSED = 5u;
   |           ^^^^^^
Lint.luc:5:16: warning[clarinet:noop]: `x + 0`: adding zero has no effect; write `x`
 5 |         return x + 0;
   |                ^^^^^
```

The Clarinet project that `lucidc build` writes sets this up in a `[linter]` section. Only the contracts written in Lucid are linted. The lints that Lucid reports itself, or that flag the Clarity it writes on purpose, are off.

- **A lint on a declaration** that its message names (a constant, a state variable, a map, a token, an imported trait) stands at the name of that declaration, under its Lucid name. A map published as `ledger` with `@name` is named `entries`, as the source declares it.
- **Any other lint** stands at the Lucid that produced the flagged Clarity: the expression (`x + 0`, `xs.as_max_len(5)`, `{ a: 1u }`), a tuple type at its braces, the text of a `clarity` block as written. A struct of one field is reported once, at the braces of its declaration, whatever the types that name it.
- **The message is in Lucid terms**: `&&`, `||`, `!`, `==` and `0u` where Clarinet writes `and`, `or`, `not`, `is-eq` and `u0`; the operand to keep as the source writes it (`write `x``); `state variable` and `is never assigned: a `const` would do` for `data variable … never modified`.
- **A message that Lucid does not know**, from another version of Clarinet, is relayed as Clarinet writes it, with its place in the generated contract: line, column and text. So is a lint in a constant imported from another file, which stands at the import.

<!-- lucid program Placed.luc
contract Placed {
    struct Owner { who: principal }
    map deposits: Map<Owner, uint>;
    map holders: Map<{ owner: principal }, Owner>;

    public fn deposit(amount: uint): Result<bool, uint> {
        deposits[{ who: tx.sender }] = amount;
        holders[{ owner: tx.sender }] = { who: tx.sender };
        return ok(true);
    }
    readonly fn flag(c: bool): bool { return c && true; }
}
-->
```text
Placed.luc:2:18: warning[clarinet:unnecessary_tuple]: `{ who: principal }` is a tuple type of a single field: use the type of its field directly
 2 |     struct Owner { who: principal }
   |                  ^^^^^^^^^^^^^^^^^^
Placed.luc:3:9: warning[clarinet:unused_map]: map `deposits` is written but never read
 3 |     map deposits: Map<Owner, uint>;
   |         ^^^^^^^^
Placed.luc:4:9: warning[clarinet:unused_map]: map `holders` is written but never read
 4 |     map holders: Map<{ owner: principal }, Owner>;
   |         ^^^^^^^
Placed.luc:4:22: warning[clarinet:unnecessary_tuple]: `{ owner: principal }` is a tuple type of a single field: use the type of its field directly
 4 |     map holders: Map<{ owner: principal }, Owner>;
   |                      ^^^^^^^^^^^^^^^^^^^^
Placed.luc:11:46: warning[clarinet:noop]: `c && true`: `true` is the identity element for `&&` and has no effect; write `c`
 11 |     readonly fn flag(c: bool): bool { return c && true; }
    |                                              ^^^^^^^^^
```

| Lint of Clarinet | Verdict | Why |
|---|---|---|
| `unused_const`, `unused_data_var`, `unused_map`, `unused_token`, `unused_trait` | Relayed at the declaration | A declaration that nothing uses, or a variable never written (a constant would do), a map never read or never written, a token never minted, a trait alias named only in private functions. `unused_const` is not relayed for an imported constant, which `unused-import` reports |
| `error_const` | Relayed at the declaration | Two `ERR_` constants with the same error value, or an `ERR_` constant that is not an `err(…)` |
| `noop` | Relayed at the expression, one message excepted | An operation without effect: adding zero, `&& true`… Its claim that `(- x)` has no effect is false (`(- 5)` is -5 in Clarity, checked in `clarinet console`) and flags every `-x` of Lucid: that message is not relayed |
| `unnecessary_as_max_len` | Relayed at the expression | `xs.as_max_len(n)` with a bound that the list already has |
| `unnecessary_tuple` | Relayed at the expression or the type | A tuple of one field, written in the source (`{ a: x }`, `{ owner: principal }`, a struct of one field); the spread `{ ...b, f: x }`, `(merge b { f: x })`, is not flagged, nor `{ f: x, ...b }`, `(merge { f: x } b)` |
| `at_block`, `renamed_builtin` | Relayed, never seen | `at-block` and the renamed names are refused in Clarity 7, or not flagged (`element-at`, `index-of`): no Lucid contract triggers them |
| `panic`, `unused_binding`, `unused_private_fn` | Not relayed | Lucid reports them as `unwrap-panic`, `unused-binding` and `unused-private`; Clarinet's `unused_binding` also flags a parameter, which Lucid never reports (a parameter belongs to the ABI) |
| `flatten_variadic` | Not relayed | It flags a nesting that Lucid keeps on purpose: `a && b && c` is `(and a b c)` and `a + b + c` is `(+ a b c)` when `c` is inert, but `a + b + f(x)` stays `(+ (+ a b) (f x))`, where `a + b` is checked before the call, and so does a right nesting `a + (b + c)`, which the source writes |
| `unnecessary_public` | Not relayed | It flags a public function that only prints events (an event is only recorded by a transaction, which calls a public function) or that a trait requires public |
| `case_binding`, `case_const`, `case_data_var`, `case_fn`, `case_map`, `case_token`, `case_trait` | Not relayed | Style: Lucid sets the Clarity names (naming rule, `@name`); `case_trait` would flag every trait alias in PascalCase |
| `call_checker` | Error | Not a lint: an error of the generated contract, reported as such |

**Silencing a lint of Clarinet.** A relayed lint is a warning like the others. `--deny-warnings` and `deny_warnings` block on it. `@allow(clarinet:unused_const)` before `contract` or a function silences it there, and `"allow": ["clarinet:unused_const"]` in `lucid.json` silences it in the whole project. A lint at an expression is also silenced by an `@allow` before the statement that holds it, the closest `@allow` winning: `@allow(clarinet:noop)` before `let y = x * 1;` silences that statement only. A lint on a declaration (`unused_const`, `unused_data_var`, `unused_map`, `unused_token`, `unused_trait`, `error_const`) is silenced before `contract` or a function only. No lint of Clarinet is silenced before an import. Those `@allow` are refused, with the reason. An `@allow(clarinet:…)` that silences nothing is reported by `unused-allow`. A lint that Lucid does not relay, or an unknown one, is refused in `@allow` and in `allow`, with the reason or the list of relayed lints: `` the Clarinet lint `panic` in `@allow(…)` is not relayed by Lucid: Lucid reports `x!` as `unwrap-panic` ``.

Lucid filters the lints itself. It never writes Clarinet's `;; #[allow(…)]` comments into the Clarity: each would cost runtime at every call ([Cost of the Clarity Coin transfer](verification.md#cost-of-the-clarity-coin-transfer)).
