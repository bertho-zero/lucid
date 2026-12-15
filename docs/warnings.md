# Warnings

A warning flags code that compiles and that Clarity accepts, but that often hides a mistake. Each warning has a name, which `@allow(name)` takes to silence it where the code is meant.

The compiler writes its warnings to standard error, in the format of its errors, with `warning[name]:` where an error has `error:` ([Error messages](project.md#error-messages)). The compilation succeeds, and the Clarity is the same with or without them:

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

When a compilation fails, its warnings follow its errors.

## The warnings

Each section gives what the warning flags, an example and its message, which says what to write instead.

### `unwrap-panic`

`x!` aborts the transaction when `x` is `none` or an `err`, and the caller gets no error code. `?? return err(…)`, `?` and `match` leave with an error that the caller can read ([Forcing a value](errors.md#forcing-a-value)).

<!-- lucid program Registry.luc
contract Registry {
    map owners: Map<uint, principal>;

    public fn claim(id: uint): Result<bool, uint> {
        owners[id] = tx.sender;
        return ok(true);
    }

    readonly fn owner_of(id: uint): principal {
        return owners[id]!;
    }
}
-->
```text
Registry.luc:10:16: warning[unwrap-panic]: `!` aborts the transaction without an error code if the value is none or err(…): the caller will not know why. Prefer `?? return err(…)`, `?` or `match`; if the failure is impossible, say so with `@allow(unwrap-panic)`
 10 |         return owners[id]!;
    |                ^^^^^^^^^^^
```

`x!` on a response that is never an `err`, such as the result of `sbtc_token.get_balance(who)`, is not flagged.

### `sender-in-as-contract`

`tx.sender` or `contract.caller` read in the body of `as contract`, where both are the contract itself. A withdrawal that pays `tx.sender` there pays the contract back ([Paying from the contract](assets.md#paying-from-the-contract-as-contract)).

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    public fn withdraw(amount: uint): Result<bool, uint> {
        let balance = balances[tx.sender] ?? 0;
        require(amount <= balance, err(1));
        balances[tx.sender] = balance - amount;
        return as contract with stx(amount) { stx.transfer(amount, contract.self, tx.sender)? };
    }
}
-->
```text
Vault.luc:8:83: warning[sender-in-as-contract]: in the body of `as contract`, tx.sender is the contract itself, not the caller. For the caller, bind it before the block (`let caller = tx.sender;`); for the contract, write contract.self
 8 |         return as contract with stx(amount) { stx.transfer(amount, contract.self, tx.sender)? };
   |                                                                                   ^^^^^^^^^
```

The allowances after `with` are evaluated before the sender changes, and are not flagged.

### `all-assets-unsafe`

The allowance `all_assets_unsafe`, which lets the block move every asset of the contract ([Allowing everything](assets.md#allowing-everything-all_assets_unsafe)).

<!-- lucid program Treasury.luc
contract Treasury {
    const OWNER = tx.sender;

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        require(contract.caller == OWNER, err(100));
        return as contract with all_assets_unsafe { stx.transfer(amount, contract.self, to)? };
    }
}
-->
```text
Treasury.luc:6:33: warning[all-assets-unsafe]: `all_assets_unsafe` lets the block move out all the assets of the contract, without limit: the protection of `as contract` is gone. List the allocations (stx(…), ft(…), nft(…)); if this is intended, say so with `@allow(all-assets-unsafe)`
 6 |         return as contract with all_assets_unsafe { stx.transfer(amount, contract.self, to)? };
   |                                 ^^^^^^^^^^^^^^^^^
```

### `unused-binding`

A `let`, or a binder of `match` or `if let`, that nothing reads: often a value computed and then forgotten. To ignore a value on purpose, name it `_` or start its name with `_` ([The `_` prefix](naming.md#the-_-prefix-a-binding-ignored-on-purpose)).

<!-- lucid program Shop.luc
contract Shop {
    const SELLER = tx.sender;

    public fn buy(price: uint): Result<uint, uint> {
        let fee = price / 100;
        stx.transfer(price, tx.sender, SELLER)?;
        return ok(price);
    }
}
-->
```text
Shop.luc:5:13: warning[unused-binding]: `fee` is never read; to ignore the value on purpose, write `_fee` or `_`
 5 |         let fee = price / 100;
   |             ^^^
```

A parameter is never flagged: it belongs to the interface of the function.

### `unused-private`

A `private` function that nothing in the contract calls.

<!-- lucid program Shop.luc
contract Shop {
    const SELLER = tx.sender;

    private fn fee_of(price: uint): uint {
        return price / 100;
    }

    public fn buy(price: uint): Result<uint, uint> {
        stx.transfer(price, tx.sender, SELLER)?;
        return ok(price);
    }
}
-->
```text
Shop.luc:4:16: warning[unused-private]: private function `fee_of` is called nowhere in the contract; remove it, or keep it with `@allow(unused-private)`
 4 |     private fn fee_of(price: uint): uint {
   |                ^^^^^^
```

A function given to `map`, `filter` or `fold`, or named in a `clarity` block, is called.

### `allocation-id-type`

The identifiers of an allowance `nft(token, ids)` of another type than those of the token. Clarity accepts them, but they match no token: the allowance lets nothing out, and the block fails at the first transfer.

<!-- lucid program Gallery.luc
contract Gallery {
    const OWNER = tx.sender;

    token art: NonFungible<uint>;

    public fn mint(id: uint): Result<bool, uint> {
        require(contract.caller == OWNER, err(100));
        return art.mint(id, contract.self);
    }

    public fn give(to: principal): Result<bool, uint> {
        require(contract.caller == OWNER, err(100));
        return as contract with nft(art, [1, 2]) { art.transfer(1, contract.self, to)? };
    }
}
-->
```text
Gallery.luc:13:42: warning[allocation-id-type]: the identifiers of this allocation are of type int, but the token `art` is a NonFungible<uint>: no identifier can match, the allocation lets no token out. A literal without suffix is an int here, as Clarity accepts identifiers of any type: write `[1u, 2u]`
 13 |         return as contract with nft(art, [1, 2]) { art.transfer(1, contract.self, to)? };
    |                                          ^^^^^^
```

### `unchecked-responses`

A statement whose value is a list of responses that nothing handles. Clarity refuses a response left in the middle of a block, but not a list of them, so an element that fails goes unnoticed ([A list of responses](lists.md#a-list-of-responses)).

<!-- lucid program Payroll.luc
contract Payroll {
    const TREASURY = tx.sender;

    private fn pay(amount: uint): Result<bool, uint> {
        return stx.transfer(amount, tx.sender, TREASURY);
    }

    public fn pay_all(amounts: List<uint, 5>): Result<bool, uint> {
        amounts.map(pay);
        return ok(true);
    }
}
-->
```text
Payroll.luc:9:9: warning[unchecked-responses]: this statement returns a list of responses, of type List<Result<bool, uint>, 5>, that nothing handles: an err(…) returned for an element would go unnoticed, without aborting the transaction. Reduce the list with `.fold(f, ok(true))`, where f keeps the first error, then handle the result with `?`; to ignore it on purpose, `let _ = … ;`
 9 |         amounts.map(pay);
   |         ^^^^^^^^^^^^^^^^
```

### `unchecked-insert`

A statement `m.insert(k, v);`. `insert` writes nothing when the key exists, and its result, `false` then, is the only sign of it ([Insert and delete](storage.md#insert-and-delete)).

<!-- lucid program Names.luc
contract Names {
    map owners: Map<Ascii<32>, principal>;

    public fn register(name: Ascii<32>): Result<bool, uint> {
        owners.insert(name, tx.sender);
        return ok(true);
    }

    readonly fn owner_of(name: Ascii<32>): principal? {
        return owners[name];
    }
}
-->
```text
Names.luc:5:9: warning[unchecked-insert]: `owners.insert(name, tx.sender)` writes nothing if the key already exists, and its result (false in that case) is ignored. To write in every case: `owners[name] = tx.sender;`; to require a new key: `require(owners.insert(name, tx.sender), ERR)`; to ignore it on purpose: `let _ = owners.insert(name, tx.sender);`
 5 |         owners.insert(name, tx.sender);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

### `fold-order`

`xs.fold(f, initial)` where `f` looks written for a `reduce`, the accumulator first. Clarity passes the element first ([`fold`](lists.md#fold)). The warning reads the names of the parameters (`acc`, `total`, `item`…), or a native function that is not commutative, such as `clarity::pow`.

<!-- lucid program Budget.luc
contract Budget {
    private fn subtract(acc: uint, cost: uint): uint {
        return acc - cost;
    }

    readonly fn remaining(budget: uint, costs: List<uint, 10>): uint {
        return costs.fold(subtract, budget);
    }
}
-->
```text
Budget.luc:7:27: warning[fold-order]: `subtract` is called as subtract(element, accumulator), but its first parameter is named `acc`: Clarity passes the element first, the reverse of reduce. Both have the type uint: the swap compiles. Declare `fn subtract(cost: uint, acc: uint)`, or @allow(fold-order)
 7 |         return costs.fold(subtract, budget);
   |                           ^^^^^^^^
```

### `unreadable-height`

A block read at a height that Clarity never reads, so that the result is always `none`: the current block, or a later one ([The current block is never readable](stdlib.md#blocks-read-at-a-height)).

<!-- lucid program Feed.luc
contract Feed {
    readonly fn age(): uint {
        let now = block.info(block.height).time ?? 0;
        return block.time - now;
    }
}
-->
```text
Feed.luc:3:30: warning[unreadable-height]: `block.info(block.height).time` is always none: Clarity reads only the blocks before the current one, whose heights are below `block.height`. The time of the current block is `block.time`; the last readable block is `block.height - 1`
 3 |         let now = block.info(block.height).time ?? 0;
   |                              ^^^^^^^^^^^^
```

The warning reads the height that the source writes, a member of `block` plus or minus a literal, in place or through a `let`. A height computed otherwise, a parameter or a variable is not flagged.

### `height-domain`

A height of another kind than the one the read takes: a tenure count or a Bitcoin height given to `block.info` or `block.tenure_info`, which take a Stacks block height, or a Stacks height given to `block.burn_info` ([Three kinds of height](stdlib.md#blocks-read-at-a-height)). In simnet the three heights advance together, and a test does not reveal the mistake.

<!-- lucid program Lottery.luc
contract Lottery {
    readonly fn seed(): Buff<32>? {
        return block.tenure_info(block.tenure_height).vrf_seed;
    }
}
-->
```text
Lottery.luc:3:34: warning[height-domain]: `block.tenure_height` is a tenure count, but `block.tenure_info(height)` takes a Stacks block height, such as `block.height - 1`. The two differ on mainnet, where a tenure holds several blocks
 3 |         return block.tenure_info(block.tenure_height).vrf_seed;
   |                                  ^^^^^^^^^^^^^^^^^^^
```

### `deep-nesting`

A function whose Clarity nests deeper than the simnet of Clarinet 4.3.0 deploys, about 40 lists. The contract is valid, and a Stacks node accepts it, but its tests in simnet cannot run; the error of the simnet does not say where, the warning does.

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
DeepNesting.luc:25:13: warning[deep-nesting]: the Clarity of `numbers` nests 42 lists deep here, beyond the 41 that the simnet of Clarinet 4.3.0 deploys in a function body (`Failed to deserialize vm.Value`); `clarinet check` and a Stacks node accept 132. To test the contract in the simnet, move part of the body into a private function
 25 |             count += 1;
    |             ^^^^^
```

The warning is computed on the Clarity, so its `@allow` goes before the function or `contract`, not before a statement. Guards are lowered flat and do not nest ([Depth of the produced Clarity](control-flow.md#depth-of-the-produced-clarity)).

### `unchecked-sender`

A public function that moves or burns tokens of the contract from a principal given as a parameter, with no check of the caller before it. Unlike `stx.transfer`, `coin.transfer` and `art.burn` move the tokens of whatever principal they name ([Tokens](storage.md#tokens)), so such a function lets anyone move anyone's tokens:

```lucid
contract Token {
    token coin: Fungible;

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

A check of the caller is a `require`, a guard or an exit before the operation whose condition names `tx.sender` or `contract.caller`:

- one that also names the parameter covers it: `require(tx.sender == sender, …)`;
- one that names no parameter is a role check, and covers them all: `require(contract.caller == ADMIN, …)`, or a function of the contract that checks the caller;
- a private function that receives the parameter is followed, with its own checks.

Checking another parameter than the sender, `require(tx.sender == recipient, …)`, is still flagged. When something else authorises the call, a signature or an allowance, say so with `@allow(unchecked-sender)`.

A sender taken from a field of a parameter is not flagged: `coin.transfer(m.amount, m.from, m.to)`, where `m` is a struct given as a parameter, gives no warning, though the same transfer from a parameter `sender` does. Check such a sender yourself.

### `unused-import`

A name imported that the file never uses: a struct, a type alias, a constant, a contract imported by name or a trait.

<!-- lucid program Desk.luc
import oracle from .oracle;

contract Desk {
    readonly fn quote(quantity: uint): uint {
        return quantity * 100;
    }
}
-->
```text
Desk.luc:1:8: warning[unused-import]: `oracle` is imported and never used; remove it from the import
 1 | import oracle from .oracle;
   |        ^^^^^^
```

A trait named only by `implements` is used.

### `unused-doc`

A `///` doc comment that documents no declaration: inside a function or `init`, before an import, a parameter or `init`, after code on its line ([Doc comments](documentation.md#doc-comments)).

<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    public fn deposit(amount: uint): Result<uint, uint> {
        /// Adds the amount to the total.
        total += amount;
        return ok(total);
    }
}
-->
```text
Vault.luc:5:9: warning[unused-doc]: this doc comment documents nothing: a `///` comment documents a declaration; inside a function, write `//`
 5 |         /// Adds the amount to the total.
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

### `doc-tag`

A doc comment that Lucid does not read as written: a tag of another convention (`@notice`, `@dev`, `@returns`), a separator after the name of a tag, a paragraph after the tags, `/** … */` before a declaration ([Tags](documentation.md#tags-param-and-error)).

<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    /// Adds `amount` to the total.
    ///
    /// @notice Anyone may deposit.
    public fn deposit(amount: uint): Result<uint, uint> {
        total += amount;
        return ok(total);
    }
}
-->
```text
Vault.luc:6:9: warning[doc-tag]: `@notice` is not a Lucid doc tag: the first paragraph of a doc comment is its summary; remove `@notice`
 6 |     /// @notice Anyone may deposit.
   |         ^^^^^^^
```

### `doc-reference`

A `@param`, an `@error` or a `[link]` of a doc comment that names nothing: a misspelt parameter, a constant that is not an error, a declaration that does not exist ([Links](documentation.md#links)).

<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    /// Adds `amount` to the total.
    ///
    /// @param amout The amount, in µSTX.
    public fn deposit(amount: uint): Result<uint, uint> {
        total += amount;
        return ok(total);
    }
}
-->
```text
Vault.luc:6:16: warning[doc-reference]: `@param amout` names no parameter of `deposit`: its parameter is `amount`; did you mean `amount`?
 6 |     /// @param amout The amount, in µSTX.
   |                ^^^^^
```

### `doc-errors`

Once the doc of a function lists one `@error`, the list must be the error constants that the function returns: a constant it leaves out, or one that the function never returns, is flagged ([The errors a function returns](documentation.md#the-errors-a-function-returns)).

<!-- lucid program Vault.luc
contract Vault {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100);
    const ERR_PAUSED = err(101);
    const ERR_ZERO = err(102);

    state paused: bool = false;
    state total: uint = 0;

    public fn pause(): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        paused = true;
        return ok(true);
    }

    /// Adds `amount` to the total.
    ///
    /// @error ERR_ZERO The amount is zero.
    public fn deposit(amount: uint): Result<uint, uint> {
        require(!paused, ERR_PAUSED);
        require(amount > 0, ERR_ZERO);
        total += amount;
        return ok(total);
    }
}
-->
```text
Vault.luc:18:9: warning[doc-errors]: the doc of `deposit` lists its errors but not `ERR_PAUSED`, which `deposit` returns at line 20 (`require(!paused, ERR_PAUSED);`): add `@error ERR_PAUSED`
 18 |     /// @error ERR_ZERO The amount is zero.
    |         ^^^^^^
```

A function without `@error` is not checked, nor are the errors of native operations and of other contracts, which are no constants.

### `xor-power`

`a ^ b` whose left operand is `2` or `10`, or whose two operands are literals. `^` is an exclusive or, as in Rust, Solidity and JavaScript: `10 ^ 6` is 12, not a million ([Bitwise operators and powers](stdlib.md#bitwise-operators-and-powers)).

<!-- lucid program Coin.luc
contract Coin {
    const DECIMALS = 6;

    readonly fn one_token(): uint {
        return 10 ^ DECIMALS;
    }
}
-->
```text
Coin.luc:5:16: warning[xor-power]: `10 ^ DECIMALS` is an exclusive or, not a power: for 10 to the power DECIMALS, write `10 ** DECIMALS`; if the exclusive or is meant, say so with `@allow(xor-power)`
 5 |         return 10 ^ DECIMALS;
   |                ^^^^^^^^^^^^^
```

### `unused-allow`

An `@allow(name)` that silences no warning where it is written. Left behind after a fix, it would later silence a new warning without review.

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    public fn deposit(amount: uint): Result<bool, uint> {
        balances[tx.sender] = (balances[tx.sender] ?? 0) + amount;
        return ok(true);
    }

    @allow(unwrap-panic)
    readonly fn balance_of(who: principal): uint {
        return balances[who] ?? 0;
    }
}
-->
```text
Vault.luc:9:12: warning[unused-allow]: `@allow(unwrap-panic)` silences no warning where it is written: remove it. An @allow without purpose would later silence, unreviewed, a new warning
 9 |     @allow(unwrap-panic)
   |            ^^^^^^^^^^^^
```

The `allow` field of `lucid.json` is not flagged: not every contract of a project needs what it allows.

## Lints of Clarinet

Clarinet lints the Clarity that the compiler writes, and Lucid relays some of its lints as warnings named `clarinet:<lint>`, at the Lucid that produced the flagged Clarity and in Lucid terms:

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

| Lint of Clarinet | What it flags |
|---|---|
| `unused_const`, `unused_map`, `unused_token`, `unused_trait` | A declaration that nothing uses, a map never read or never written, a token never minted |
| `unused_data_var` | A `state` variable never read, or never assigned: a `const` would do |
| `error_const` | Two error constants with the same value |
| `noop` | An operation without effect: `x + 0`, `c && true` |
| `unnecessary_as_max_len` | `xs.as_max_len(n)` with a bound that the list already has |
| `unnecessary_tuple` | A tuple of one field, or a struct of one field |
| `at_block`, `renamed_builtin` | `at-block`, and `with-stacking`, which Clarity 6 renamed `with-staking`: Clarity 7 has neither, and refuses them first |

The other lints are not relayed: `panic`, `unused_binding` and `unused_private_fn` repeat warnings of Lucid, and `flatten_variadic`, `unnecessary_public` and the `case_*` lints flag the Clarity or the names that Lucid writes on purpose.

## Making warnings blocking

`--deny-warnings`, or `"deny_warnings": true` in `lucid.json`, refuses a compilation that has a warning, and writes nothing:

```text
$ lucidc Shop.luc -o shop.clar --deny-warnings
Shop.luc:4:16: warning[unused-private]: private function `fee_of` is called nowhere in the contract; remove it, or keep it with `@allow(unused-private)`
 4 |     private fn fee_of(price: uint): uint {
   |                ^^^^^^
lucidc: error: compilation refused: 1 warning with --deny-warnings; fix it, or silence an intended warning with `@allow(name)`
```

A project that `lucidc new` writes sets `"deny_warnings": true`.

## Silencing a warning

`@allow(name)` silences a warning where it is written: before a statement, a function, `init`, a constant, a state variable, a map, a token, an import or `contract`. A comment says why, for the reviewer:

<!-- lucid context: const ERR_NOT_APPROVED = err(403); trait proposal { fn execute(): Result<bool, uint>; } map approved: Map<principal, bool>; public fn approve(target: principal): Result<bool, uint> { approved[target] = true; return ok(true); } -->
```lucid
// An approved proposal acts for the DAO, with all its assets: that is its role.
@allow(all-assets-unsafe)
public fn execute(target: Trait<proposal>): Result<bool, uint> {
    require(approved[contract.of(target)] ?? false, ERR_NOT_APPROVED);
    return as contract with all_assets_unsafe { target.execute()? };
}
```

The closest `@allow` silences the warning, and one that silences nothing is flagged by [`unused-allow`](#unused-allow). Before a constant, a state variable, a map or a token, it covers that declaration and its value: `@allow(unwrap-panic)` before `const PRODUCT = source.profile(contract.self)!;` silences that `!` alone, not those of the contract. `@allow` takes several names, and a name that is no warning is an error. A lint of Clarinet is silenced the same way, `@allow(clarinet:noop)`, and a lint on a declaration, `@allow(clarinet:unused_const)`, before that declaration or `contract`. In a file without `contract`, `@allow` stands only before an import, and the `allow` of `lucid.json` silences the warnings of its declarations.

For a whole project, the `allow` field of `lucid.json` silences a warning in every contract, and `deny_warnings` does not block on it:

```json
"allow": ["unused-private"]
```

No option of the command line silences a warning: what is silenced is written in the sources of the project.
