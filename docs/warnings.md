# Warnings

A warning flags a construct that compiles, that Clarity accepts, and that often hides a defect. It is written to standard error, once Clarinet has validated the contract, in the format of errors: position, message, source line, underlined expression; when the compilation fails, after its errors (v0.14: the warnings of Lucid are computed whatever the errors, but `deep-nesting`, which needs the Clarity of a contract that the lowering refused). It is introduced by `warning` and its stable name in brackets, `warning[name]:`, where an error has `error:` (see [Error messages](project.md#error-messages)). The compilation succeeds, and the generated Clarity is the same with or without warnings. Besides its twenty warnings, Lucid relays some of the lints that Clarinet finds in the produced Clarity, named `clarinet:<lint>` ([Lints of Clarinet](#lints-of-clarinet), v0.12).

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

| Name | What is flagged | What is not |
|---|---|---|
| `unwrap-panic` | `x!`: if `x` is `none` or `err(…)`, the transaction aborts without an error code that the caller can read; `r.err()!` likewise, on `ok(…)` | `x ?? default`, `x ?? return e`, `x?`, `match`; `x!` on a response whose error type is `none`, the result of a function that returns no `err` (`sbtc_token.get_balance(who)`, a private function that only returns `ok(…)`), which cannot abort on that side (v0.15) |
| `sender-in-as-contract` | `tx.sender` or `contract.caller` read in the body of an `as contract`, where they are the contract itself (a withdrawal `stx.transfer(amount, contract.self, tx.sender)` there goes back to the contract) | The caller bound before the block (`let caller = tx.sender;`), `contract.self`, the allocations (evaluated before the sender changes), `restrict assets`, which does not change the sender |
| `all-assets-unsafe` | The allocation `all_assets_unsafe`, which removes every limit on the asset outflows of the block | Enumerated allocations, a block without allocation |
| `unused-binding` | A `let`, or a binder of `match` or `if let`, that nothing reads | A name prefixed with `_`, `_` alone, a parameter (never flagged, published or not), a binding read in a `clarity` block |
| `unused-private` | A `private` function that nothing in the contract calls | A function called by another one, by a constant, by an initial value, given to `map`, `filter` or `fold` (`xs.map(double)`), or named in a `clarity` block; `public` and `readonly` functions |
| `allocation-id-type` | The identifiers of an allocation `nft(token, ids)` (or `nft(contract.self, "name", ids)`) whose type is not that of the declared token: `nft(art, [1, 2])` on a `Token<uint>` is a list of `int`, which Clarity accepts and which matches no token. The allocation then authorises nothing, and the block returns `err(…)` at the first outflow | Identifiers of the token's type (`[1u, 2u]`, a list of `uint`), an empty list, `"*"`, the token of another contract, whose type is not known |
| `unchecked-responses` | A statement whose value is a list of responses that nothing handles: `amounts.map(pay);` when `pay` returns a `Result`. Clarity refuses a response left in the middle of a block, not a list of responses: the failure of one element would go unnoticed | The list reduced then handled (`amounts.map(pay).fold(first_error, ok(true))?`), returned, bound by `let` (`let _ = …;` to ignore it on purpose), or a list of other values |
| `unchecked-insert` | A statement `m.insert(k, v);` on a map of the contract (Lucid or `clarity` block): `map-insert` writes nothing if the key already exists and then returns `false`, which nothing reads. The message gives the spelling that matches the intent: `m[k] = v;`, `require(m.insert(k, v), ERR)`, `let _ = m.insert(k, v);` | The result required, bound (`let _ = …;`), returned or combined; `m[k] = v;` and `m.set(k, v);`, which always write; `m.delete(k);`, after which the entry is absent in every case |
| `fold-order` | `xs.fold(f, initial)` when `f` seems written for a `reduce`, which passes the accumulator first: a function of the contract whose reversed parameter order also type-checks and whose first parameter has an accumulator name (`acc`, `accum`, `accumulator`, `total`, `sum`, `carry`, `memo`, `prev`, `previous`, `prior`, `running`, `agg`) or whose second parameter has an element name (`x`, `item`, `element`, `elem`, `el`, `entry`, `current`, `cur`), ignoring case and a leading `_`; a native function that is not commutative (`` clarity::`-` ``, `` clarity::`/` ``, `clarity::mod`, `clarity::pow`, `clarity::bit_shift_left`, `clarity::bit_shift_right`). The message gives the declaration in Clarity's order, or the function to write | `(n, acc)`, `(a, b)`, `(result, prior)`, `(byte, acc)`: Clarity's order, or names that say nothing; an accumulator named `acc` whose type forbids the swap; a commutative native (`+`, `*`, `and`, `or`…) |
| `unreadable-height` | A block read at a height that Clarity never reads, the result always `none`: `block.info(block.height)` (any property), `block.tenure_info(block.height)`, `block.height` plus a literal (`block.height + 1`, `0 + block.height`), and `block.burn_info(block.burn_height + k)` with a literal `k` above 0; directly or through a `let` bound to such a height (`let now = block.height; block.info(now).time`). Clarity reads only the Stacks blocks before the current one, and the Bitcoin blocks up to the current one | `block.info(block.height - 1)`, `block.burn_info(block.burn_height)` (the current Bitcoin block is readable), a parameter, a state variable or a constant (`const START = block.height;` is the height of the deployment), a height computed otherwise (`block.height - n`) |
| `height-domain` | A height of another kind than the one the family takes: `block.tenure_height` or `block.burn_height` given to `block.info` or `block.tenure_info`, which take a Stacks block height (`block.tenure_info(h)` is the tenure of block `h`, not tenure number `h`); `block.height` or `block.tenure_height` given to `block.burn_info`, which takes a Bitcoin block height. The member alone, plus or minus an integer literal, directly or through a `let`. In simnet, the three heights advance together and a test does not reveal the mistake; on mainnet, they diverge | The right kind (`block.tenure_info(block.height - 1)`), a parameter, a height computed otherwise (`block.burn_height - start + offset`, which may be a deliberate conversion): the warning reports only what the source states |
| `deep-nesting` | A function whose produced Clarity nests deeper than the simnet of Clarinet 4.2.0 deploys a function body: 41 lists around a name, a number, a bool or `none`, 40 around a buffer or a standard principal, 39 around a string or a contract principal, the `define` at 1. The simnet refuses the contract (`Failed to deserialize vm.Value`), while `clarinet check` and a node accept up to 132 lists. Reported where the first list goes too deep | A function within the limit; the terminal guards that S1 would nest, which the compiler lowers flat instead (see [Depth](control-flow.md#depth-of-the-produced-clarity)); constants and initial values, which the simnet does not store that way; beyond 132 lists, an error, not a warning |
| `unchecked-sender` | A token of the contract moved or burned from a parameter of a public function that no check of the caller guards (v0.12; v0.14 for role checks): `coin.transfer(amount, sender, recipient)` or `art.burn(id, owner)` where `sender` or `owner` is a parameter, a `let` that holds it, or the content of an optional parameter, directly or through a private function or a `map`, `filter` or `fold` that reaches it. `ft-transfer?`, `nft-transfer?`, `ft-burn?` and `nft-burn?` move the tokens of whatever principal they are given, unlike `stx.transfer`: anyone can then move anyone's tokens | A guard before the operation that names the caller (`tx.sender`, `contract.caller`, a `let` of one of them, or a function of the contract that reads one), and either the parameter: `require(tx.sender == sender, …)`, `require(tx.sender == sender \|\| contract.caller == sender, …)`, `if sender != tx.sender { return … }`, an allowance read at `{ owner: sender, spender: tx.sender }`, a private function that checks it; or no parameter at all, a role check: `require(contract.caller == CONTROLLER, …)`, a data variable, `admins[contract.caller]` or a `let` of it, `is_admin()`, one operand of `&&`; not a call of another contract in the operand of `?`, `?? return` or `!`. A sender that is not a parameter (`tx.sender`, `contract.self`, a constant, a value read from storage, a field of a parameter); a token of another contract |
| `unused-import` | A name imported that the file never uses (v0.12): a struct, a type alias or a constant of a file, a contract imported by name, a trait. Reported at the name in the import, in a contract as in a file without `contract`, whose imports serve its own structs and constants | A trait named only by `implements` or by `<Alias>` in a `clarity` block; a constant used only by another imported constant is not used: it is copied anyway ([Imports](contracts.md#imports)) |
| `unused-doc` | A `///` doc comment that documents no declaration (v0.13): in a function body, at the end of a block, after code on the same line, before an import, a parameter, a field of a tuple type or a `clarity` block, at the end of the contract or of the file. The message says where the text belongs | A doc comment before a declaration, among its attributes, before a field of a struct or a method of an interface ([Documenting a contract](documentation.md)); `////`, `//` and `/* … */` comments |
| `doc-tag` | A doc comment whose tags or text Lucid does not read as written (v0.13): a tag of another convention (`@notice`, `@dev`, `@returns`, `@desc`, `@params`, `@throws`…), with the form to write; `@param` outside the doc of a function or of an interface method, `@error` outside the doc of a function; a separator after the name of a tag (`@param amount: text`); a paragraph after the tags; a `# Errors`, `# Parameters` or `# Arguments` section; `/** … */` before a declaration; `//!` at the top of a file | `@param name text` and `@error ERR_NAME text` where they apply, in their place after the prose; a line of a fenced block of code; `/** … */` elsewhere |
| `doc-reference` | A tag or a link of a doc comment that names nothing (v0.13): `@param` with a name that is not a parameter of the function or of the interface method (its parameters and the closest one are given; the Clarity spelling `token-id` gets the Lucid one), twice, without text or without a name; `@error` with a name that is no constant, a constant whose value is not `err(…)`, an imported constant under its name in its file, twice or without a name; `[name]` that names nothing, a missing member `[Quote.prise]`, a member of what is neither a struct nor an interface, the Clarity spelling of a name | The names of the file (declarations, the contract, imports by their local name, definitions of a `clarity` block), the parameters of the documented function, `Struct.field`, `interface.method`; a constant whose value is another error constant; brackets that are no link (`[text](url)`, `xs[i]`, `\[`, `[1, 2]`, a code span) |
| `doc-errors` | The `@error` list of a function that differs from the error constants it returns (v0.13), once its doc lists one `@error`: a constant that the function returns through `require`, `?? return`, `return`, the branches of its value, or through a function of the contract whose response it propagates or returns (`check(…)?`), and that the list leaves out, reported at the last `@error` with the line of the exit; a constant of the list that the function never returns ([The errors a function returns](documentation.md#the-errors-a-function-returns)) | A function without `@error`; the errors of native operations and of other contracts, which are no constants; a constant of the list that the function may return through an exit whose error no constant names (`err(e)` rebuilt by a `match`, a binding that holds a response): the list is then only checked for what it leaves out |
| `xor-power` | `a ^ b` whose left operand is the literal `2` or `10`, or whose two operands are literals (v0.14): `^` is an exclusive or, as in Rust, Solidity and JavaScript, and `10 ^ 6` is 12, not a million (Slither's `incorrect-exp`). The message gives the power, `10 ** 6` | A mask or a name on the left (`flags ^ 255`, `x ^ y`), another literal on the left with a name on the right (`7 ^ x`), `**` |
| `unused-allow` | An `@allow(name)` written before a statement, a function, an import or `contract` that silences no warning where it is written, like `#[expect]` in Rust: an `@allow` without an object would later silence a new warning without review | The `allow` field of `lucid.json`, a project setting that not every contract needs; an `@allow` replaced by the one of a closer statement is, for its part, flagged |

**The two warnings on heights** (v0.12) are syntactic: they look only at the height that the source states, a member of `block` alone or plus or minus an integer literal, written in place or bound by a `let`, so that they report nothing that could be intended. Both patterns were found in mainnet contracts: 52 read the time of the current block, always `none` (often hidden by a default of 0), and two pass `tenure-height` to `get-tenure-info?`. See [Blocks read at a height](stdlib.md#what-can-be-read).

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

**Why `deep-nesting` is a warning** (v0.12). The limit belongs to the simnet of Clarinet, a WebAssembly build that reads each function body back as JSON with the recursion limit of `serde_json`; `clarinet check`, `clarinet console` and a Stacks node, native, do not have it. The contract is valid: only its tests in the simnet cannot run. A warning says so before deployment, at the position, which the error of the simnet does not give:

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

It is computed on the Clarity produced, after the lowering: an `@allow(deep-nesting)` silences it before the function or before `contract`, not before a statement.

**`unchecked-sender`, the hole of a token** (v0.12). The `transfer` of a SIP-010 token takes its sender as a parameter, and nothing in Clarity checks it: `(ft-transfer? token amount sender recipient)` moves the tokens of `sender` whoever calls, and so do `nft-transfer?`, `ft-burn?` and `nft-burn?` (verified in simnet: another account moves and burns the tokens of a holder; `stx-transfer?` refuses the same call with `err u4`). The SIP-010 template of StxScript has the hole. Clarity leaves the authorisation of a transfer to the token contract, and the holder itself, an allowance, an escrow, a controller or an admin are all legitimate; the warning looks for the hole only, a transfer or burn that no check of the caller guards, whatever the form of the check:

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

A guard counts when it comes before the operation, on its path: `require(c, e)`, the test of a statement `if` one of whose branches returns, the test of an `if`, `if let` or `match` around the operation, the operand of `?`, `?? return` or `!` in an earlier statement. A payment, a transfer, a burn or a mint is not a check, even when it names both principals. Each operand of `&&` is a guard of its own, since all of them hold; an operand of `||` is not. A guard checks the caller when it names `tx.sender` or `contract.caller`, a `let` of one of them or of a value computed from them and from no parameter (`let admin = admins[contract.caller] ?? false;`, and the binders of an `if let` or a `match` on it), or calls a function of the contract whose body reads one, outside `as contract` (where both are the contract). Such a guard covers the parameters it names, or a binding of them: `require(tx.sender == sender, …)` covers `sender`, and `require(tx.sender == recipient, …)` before moving the tokens of `sender` is still reported, since checking the wrong parameter is almost always a typo. A guard of the caller that names no parameter is a role check, and covers them all (v0.14): `require(contract.caller == CONTROLLER, …)`, the caller compared with a constant or a data variable, `==` or `!=`, `admins[contract.caller] ?? false`, `is_admin()`, `require(contract.caller == CONTROLLER && amount > 0, …)`, `authorize()?` when `authorize` is a function of the contract that checks the caller. Once the contract restricts its caller to a principal or a role it decides, which holders that caller may touch is the contract's decision, not a hole: an owner check (`require(tx.sender == OWNER, …)` before `coin.transfer(amount, holder, …)`), reported by v0.12 and v0.13, is silent. The rule leans to reporting where it cannot tell: a condition that names a parameter checks that parameter only (`contract.caller == CONTROLLER || amount > 0` covers `amount`); a field of a parameter (`args.owner`) names the parameter; a value computed from a parameter, even with the caller (`let o = owners[id] ?? return …;` then `require(tx.sender == o, …)`), is neither a sender nor a role, so that comparing the caller with it covers nothing; and in the operand of `?`, `?? return` or `!`, a call of another contract restricts nobody, even when it is given the caller (`vault.deposit(tx.sender)?;`), though it still covers a parameter that it names with the caller. In a condition, a read of another contract that names the caller is a role check (`require(dao.is_extension(contract.caller), …)`). A private function is summarised once, by the parameters that reach the sender of an operation without a check in its body (a role check there covers them all); the public function that gives it one of its own parameters is reported at the argument, with the chain (`given to `move` (line 30), which moves tokens out of it with `art.transfer(id, sender, recipient)` (line 31)…`), so that the helper of [Collectible.luc](../examples/Collectible.luc), called after `require(contract.caller == sender, SENDER_ONLY)`, stays silent. Not followed, and documented as such: a field of a parameter as a sender (`quote.seller`, which `settle_sale` of Collectible checks against storage), a value computed from a parameter as a sender, a `clarity` block, a check written after the operation (in a public function, an `err` then rolls the transfer back, but the warning asks for the check first). `@allow(unchecked-sender)` remains for an authorisation that names no caller: a holder who signed or opened its tokens to anyone, a lapsed pass that anyone may burn.

**Why `allocation-id-type` is a warning.** Clarity accepts identifiers of any type: the type checker, which refuses nothing that Clarinet accepts, cannot make it an error. Reading `[1, 2]` as `[1u, 2u]` at this position would change the Clarity of a program that v0.9 already accepted, which the literal rule excludes: an accepted program always produces the same Clarity. The warning says what to write, and `--deny-warnings` makes it blocking.

## Making warnings blocking

`--deny-warnings`, on `lucidc FILE.luc` as on `lucidc build`, fails the compilation as soon as a warning remains; nothing is written, and the active generation of a project is not replaced. A compilation that an error already refuses writes its warnings without this refusal. The field `"deny_warnings": true` of `lucid.json` has the same effect for the whole project (`"denyWarnings"` until v0.10, refused since then with the new spelling).

```text
$ lucidc Vault.luc -o vault.clar --deny-warnings
…
lucidc: error: compilation refused: 3 warnings with --deny-warnings; fix them, or silence an intended warning with `@allow(name)`
```

## Silencing an intended warning

`@allow(name)` goes before a statement, for that statement and its blocks (since v0.11), before a function, for that function, before an import, for that import (since v0.12, which only `unused-import` concerns), or before `contract`, for the whole contract, its imports included. The closest one silences the warning. It accepts several names, can be repeated, and combines with `@name("…")` before a declaration, in any order. A name that is not the name of a warning is an error, as is an `@allow` before another kind of declaration: a typo cannot silently disable a check. A warning carried by a declaration outside a function (variable, map, struct…) is silenced by an `@allow` before `contract`.

```lucid fragment
public fn approve(id: uint): Result<bool, uint> {
    // Unknown proposal: unwrap-panic of the original.
    @allow(unwrap-panic)
    let proposal = proposals[id]!;
    …
}
```

**An `@allow` without an object is reported.** `unused-allow` (v0.11) flags a name of an `@allow` that silences nothing where it is written: `` `@allow(unwrap-panic)` silences no warning where it is written: remove it ``. This is the model of `#[expect]` in Rust: an `@allow` left behind after a fix would later silence a new warning without review. The closest of the `@allow` that name a warning silences it; a function `@allow` that the `@allow` of a statement replaces everywhere is therefore reported. `@allow(unused-allow)` keeps an `@allow` on purpose. The `allow` field of the manifest is not concerned: it is a project setting, valid for contracts that do not all need it.

**For the whole project.** The field `"allow": ["name", …]` of `lucid.json` is worth an `@allow(name)` before each `contract` of the project, without `unused-allow`; `deny_warnings` does not block on a warning allowed this way, and still blocks on the others. It is the setting for a project that keeps, for example, private functions called only from a `clarity` block of another tool: `"allow": ["unused-private"]`. An unknown name is a manifest error: `` lucid.json: unknown warning `unused_private` in `allow`; close name: unused-private; warnings: unwrap-panic, … ``. A removed warning gives the reason: `` unknown warning `non-camel-case` in `allow` (removed in 0.11: names are written in snake_case) ``, and likewise in `@allow(…)`. Silencing can therefore always be read in the sources of the project; there is no option to disable a warning from the command line, and a contract compiled alone has only its own `@allow`.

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

For `unused-binding`, the convention is the `_` prefix rather than `@allow`: `let _receipt = …;`, `err(_) => false` (see [The `_` prefix](naming.md#the-_-prefix-a-binding-ignored-on-purpose); `_receipt` is published `receipt_`).

## Lints of Clarinet

Since step 12e of v0.12, Clarinet's own lints of the produced Clarity are no longer lost: Clarinet 4.2.0 reports, for example, a constant or a state variable that nothing reads, and `lucidc` used to keep only its errors. The Clarinet project that `lucidc` writes to validate a build (and that `lucidc build` publishes) configures them in a `[linter]` section: only the contracts written in Lucid are linted, and the lints that Lucid reports itself, or that flag the Clarity Lucid writes, are disabled. The others are reported as warnings named `clarinet:<lint>`, among the warnings of Lucid, in the order of the source:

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

Since step 13b of v0.13, Lucid says where and what in its own terms, through the source map of the generated contract, which gives the Lucid source of each form of the Clarity. A lint on a declaration that its message names (a constant, a state variable, a map, a token, an imported trait) is reported at the name of that declaration, under its Lucid name (a map published as `ledger` with `@name` is named `entries`, as the source declares it); any other one at the Lucid source of the flagged Clarity: the expression (`x + 0`, `xs.as_max_len(5)`, `{ a: 1u }`), a tuple type at its braces (`{ owner: principal }`, a struct of one field once, at the braces of its declaration, whatever the types that name it), the text of a `clarity` block as written. The message is said in Lucid terms: `&&`, `||`, `!` and `==` where Clarinet writes `and`, `or`, `not` and `is-eq`, `0u` for `u0`, the operand to keep as the source writes it (`write `x``), `state variable` and `is never assigned: a `const` would do` for `data variable … never modified`. A message that Lucid does not know (another version of Clarinet) is relayed as Clarinet writes it, with the place in the generated contract, its line, column and text, as is a lint in a constant imported from another file, reported at its import, since the expression is written in that file. Until v0.13, every lint not on a declaration was reported at the declaration that produced the flagged Clarity (a function, at its name), with Clarinet's message and that place.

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
| `unnecessary_tuple` | Relayed at the expression or the type | A tuple of one field, written in the source (`{ a: x }`, `{ owner: principal }`, a struct of one field); the spread `{ ...b, f: x }`, `(merge b { f: x })`, is not flagged, nor `{ f: x, ...b }`, `(merge { f: x } b)` (v0.14) |
| `at_block`, `renamed_builtin` | Relayed, never seen | `at-block` and the renamed names are refused in Clarity 7, or not flagged (`element-at`, `index-of`): no Lucid contract triggers them |
| `panic`, `unused_binding`, `unused_private_fn` | Not relayed | Lucid reports them as `unwrap-panic`, `unused-binding` and `unused-private`; Clarinet's `unused_binding` also flags a parameter, which Lucid never reports (a parameter belongs to the ABI) |
| `flatten_variadic` | Not relayed | It flags a nesting that Lucid keeps on purpose: since v0.13 `a && b && c` is `(and a b c)` and `a + b + c` is `(+ a b c)` when `c` is inert, but `a + b + f(x)` stays `(+ (+ a b) (f x))`, where `a + b` is checked before the call, and so does a right nesting `a + (b + c)`, which the source writes |
| `unnecessary_public` | Not relayed | It flags a public function that only prints events (an event is only recorded by a transaction, which calls a public function) or that a trait requires public |
| `case_binding`, `case_const`, `case_data_var`, `case_fn`, `case_map`, `case_token`, `case_trait` | Not relayed | Style: Lucid sets the Clarity names (naming rule, `@name`); `case_trait` would flag every trait alias in PascalCase |
| `call_checker` | Error | Not a lint: an error of the generated contract, reported as such |

**Control.** A relayed lint is a warning like the others: `--deny-warnings` and `deny_warnings` block on it, `@allow(clarinet:unused_const)` before `contract` or before a function silences it there, and `"allow": ["clarinet:unused_const"]` in `lucid.json` in the whole project. Lucid filters them itself; it never writes Clarinet's `;; #[allow(…)]` comments in the Clarity. Since v0.13, a lint placed at an expression is also silenced by an `@allow` before the statement that holds it, the closest `@allow` winning as for the warnings of Lucid: `@allow(clarinet:noop)` before `let y = x * 1;` silences that statement only. This is the one form that v0.13 accepts and 0.12 refused. A lint on a declaration (`unused_const`, `unused_data_var`, `unused_map`, `unused_token`, `unused_trait`, `error_const`) is still silenced before `contract` or a function only, and no lint of Clarinet before an import: those `@allow` are refused, with the reason. An `@allow(clarinet:…)` that silences nothing is reported by `unused-allow`. A lint that Lucid does not relay, or an unknown one, is refused in `@allow` and in `allow` with the reason or the list of relayed lints (`` the Clarinet lint `panic` in `@allow(…)` is not relayed by Lucid: Lucid reports `x!` as `unwrap-panic` ``). A `;; #[allow(…)]` comment in the produced Clarity would cost runtime at each call ([The examples](examples.md)).

## Removed warnings

**`inexact-reference` and `non-camel-case` no longer exist.** Since v0.11, a reference that does not repeat the spelling of its declaration is an error, no longer a warning (see [A reference repeats the declared spelling](naming.md#a-reference-repeats-the-declared-spelling)); `@allow(inexact-reference)` is refused like an unknown name. `non-camel-case`, introduced in step 11a to flag snake_case when Lucid was written in camelCase, disappeared in step 11d: names are written in snake_case, and a capital letter is an error (see [A capital letter is an error](naming.md#a-capital-letter-is-an-error)); its name is refused with that reason.

## On the examples and the corpus

The six examples produce no warning, which the suite checks with `--deny-warnings`; their imports and those of the corpus are all used. `unchecked-sender` finds nothing to flag: Clarity Coin checks `tx.sender == sender || contract.caller == sender` before its transfer, Collectible checks `contract.caller == sender` before giving it to its private `move`, Megapont `tx.sender == sender` before its private `trnsfr`, the two receipt tokens of the Esbee system burn the receipts of a member after `require(contract.caller == CONTROLLER, …)`, a role check (until v0.14, five commented `@allow(unchecked-sender)`), and the other transfers of the corpus move the tokens of the caller, of the contract or of a principal read from storage. Of the relayed lints of Clarinet, three ports reproduce what their original declares: the two error codes that no function of `zonefile-resolver` returns, `proof-hash` and `mintpass-sale-active` of Megapont, the single-field tuples of `deposits` and an interest rate that no function of `stx-defi` changes; each is justified by a commented `@allow(clarinet:…)` before `contract`, with the same Clarity. `unchecked-insert` finds nothing to flag in the corpus: the three `insert` calls of the corpus (ExecutorDao, Megapont, DaoMultisig) read their result, in a `require` or an `if`. Neither do `fold-order`, `unused-allow`, `unreadable-height`, `height-domain` (no port reads a block at a height), `unused-doc`, `doc-tag`, `doc-reference` and `doc-errors` (the six examples are documented since v0.13, each `@error` list the errors of its function; the corpus has no doc comment) and `deep-nesting` (the ports nest at most 12 lists): the functions that the corpus gives to `fold` are written in Clarity's order (`check_err(result, prior)` of SendMany), and each `@allow` of the corpus silences a warning. In `approve` of DaoMultisig, the function's `@allow(unwrap-panic)`, which covered two `!` (T7), became one `@allow` before each of the two statements. The eight corpus ports produced 15 warnings; they are compiled with `--deny-warnings` since each one was handled ([corpus/BACKLOG.md, "Warnings"](../corpus/BACKLOG.md#warnings)): three binders renamed with `_` (published `total-due_`, `ok-value_` and `success_` since v0.11), and twelve warnings justified by a commented `@allow`, because the port reproduces the original (original `unwrap-panic`, unlimited `as-contract` of a DAO, `tx-sender` designating the contract). Since v0.15, two of them are no longer reported, the `accrued_interest!` of `stx-defi`, on a private function that returns no `err`, and their `@allow` are gone; so are three of the Esbee port, on `get-balance` of sBTC and `get-pox-info` of pox-5.
