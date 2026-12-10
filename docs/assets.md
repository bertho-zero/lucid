# Asset outflows

A contract pays from its own balance inside `as contract`, and caps what a call may take from a principal with `restrict assets`: `with` lists what may leave, and when more leaves, everything the block did is undone.

## Paying from the contract: `as contract`

`as contract with … { … }` runs its body as the contract, so that a transfer there moves the contract's own STX and tokens. Use it wherever the contract pays out of its balance; `with` lists the allowances, what may leave during the body.

```lucid
contract Vault {
    fungible share: Token;

    public fn deposit(amount: uint): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        return share.mint(amount, tx.sender);
    }

    public fn redeem(amount: uint): Result<bool, uint> {
        let owner = tx.sender;
        share.burn(amount, owner)?;
        return as contract with stx(amount) { stx.transfer(amount, contract.self, owner)? };
    }
}
```

```clarity
(define-public (redeem (amount uint))
  (let ((owner tx-sender))
    (try! (ft-burn? share amount owner))
    (as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract owner)))))
```

In the body, `tx.sender` and `contract.caller` are the contract itself. Read the caller before the block, as `owner` is here: a withdrawal that pays `tx.sender` from the body pays the contract back. The compiler warns:

<!-- lucid program Vault.luc
contract Vault {
    public fn withdraw(amount: uint): Result<bool, uint> {
        // Sends `amount` to the caller.
        return as contract with stx(amount) { stx.transfer(amount, contract.self, tx.sender)? };
    }
}
-->
```text
Vault.luc:4:83: warning[sender-in-as-contract]: in the body of `as contract`, tx.sender is the contract itself, not the caller. For the caller, bind it before the block (`let caller = tx.sender;`); for the contract, write contract.self
 4 |         return as contract with stx(amount) { stx.transfer(amount, contract.self, tx.sender)? };
   |                                                                                   ^^^^^^^^^
```

## Allowances

Each allowance after `with` caps one asset: µSTX, the units of a fungible token, a list of NFTs. A token of the contract is named by its Lucid name, and the compiler writes its Clarity name.

<!-- lucid context: const OWNER = tx.sender; const ERR_OWNER_ONLY = err(100); const ERR_LIMIT = err(101); fungible gold: Token; nonfungible badge: Token<uint>; public fn stock(amount: uint, id: uint): Result<bool, uint> { gold.mint(amount, contract.self)?; return badge.mint(id, contract.self); } -->
```lucid
public fn award(to: principal, ustx: uint, amount: uint, id: uint): Result<bool, uint> {
    require(contract.caller == OWNER, ERR_OWNER_ONLY);
    as contract with stx(ustx), ft(gold, amount), nft(badge, [id]) {
        stx.transfer(ustx, contract.self, to)?;
        gold.transfer(amount, contract.self, to)?;
        badge.transfer(id, contract.self, to)?;
    } ?? return ERR_LIMIT;
    return ok(true);
}
```

```clarity
(define-public (award (to principal) (ustx uint) (amount uint) (id uint))
  (begin
    (asserts! (is-eq contract-caller OWNER) ERR_OWNER_ONLY)
    (unwrap! (as-contract? ((with-stx ustx) (with-ft current-contract "gold" amount) (with-nft current-contract "badge" (list id)))
        (try! (stx-transfer? ustx current-contract to))
        (try! (ft-transfer? gold amount current-contract to))
        (try! (nft-transfer? badge id current-contract to))
        true) ERR_LIMIT)
    (ok true)))
```

| Allowance | Clarity | What may leave |
|---|---|---|
| `stx(amount)` | `(with-stx amount)` | At most `amount` µSTX, transfers and burns together |
| `ft(token, amount)` | `(with-ft current-contract "token" amount)` | At most `amount` units of a `fungible` token of this contract |
| `ft(contract, name, amount)` | `(with-ft contract name amount)` | The same for the token `name` of another contract; `"*"` caps each of its tokens |
| `nft(token, ids)` | `(with-nft current-contract "token" ids)` | The NFTs of a `nonfungible` token of this contract whose identifiers are in the list `ids` |
| `nft(contract, name, ids)` | `(with-nft contract name ids)` | The same for the collection `name` of another contract; `"*"` covers all of them |
| `staking(amount)` | `(with-staking amount)` | At most `amount` µSTX staked through PoX |
| `pox` | `(with-pox)` | The PoX actions that change a position |
| `all_assets_unsafe` | `(with-all-assets-unsafe)` | Everything, [below](#allowing-everything-all_assets_unsafe) |

Every asset that leaves must be covered by an allowance, or the block fails with `err(128)`. Each allowance is a cap of its own: `stx(10), stx(5)` lets 5 leave. Only what leaves counts, a transfer or a burn; what the contract receives or mints needs none. Without `with`, nothing may leave.

The token of another contract is named by its Clarity name, `ft(.wrapped, "wrapped-token", amount)`, and the compiler cannot check it: a misspelt name caps nothing, so the token it meant is not covered, and the block fails with `err(128)` when the token leaves.

## Allowing everything: `all_assets_unsafe`

`all_assets_unsafe` lifts every limit: the body, and every contract it calls, can move out all the STX, tokens and NFTs of the contract. It stands alone in the list, and only after `as contract`. Write it only when the code that runs is fixed or checked by other means, such as a proposal the members have approved; the compiler warns, and `@allow(all-assets-unsafe)` before the function says it is meant.

<!-- lucid program Dao.luc
contract Dao {
    trait proposal {
        fn execute(): Result<bool, uint>;
    }

    public fn execute(target: Trait<proposal>): Result<bool, uint> {
        // Runs any contract that implements the trait, with every asset of the DAO.
        return as contract with all_assets_unsafe { target.execute()? };
    }
}
-->
```text
Dao.luc:8:33: warning[all-assets-unsafe]: `all_assets_unsafe` lets the block move out all the assets of the contract, without limit: the protection of `as contract` is gone. List the allocations (stx(…), ft(…), nft(…)); if this is intended, say so with `@allow(all-assets-unsafe)`
 8 |         return as contract with all_assets_unsafe { target.execute()? };
   |                                 ^^^^^^^^^^^^^^^^^
```

## Limiting what a call takes: `restrict assets`

`restrict assets of p with … { … }` caps what may leave the principal `p` during its body. Use it around a call into a contract you do not control, so that the caller cannot lose more than it agreed to.

```lucid
import dex from .dex;

contract Trader {
    const ERR_SLIPPAGE = err(102);

    public fn swap(amount: uint, min_out: uint): Result<uint, uint> {
        let received = restrict assets of tx.sender with stx(amount) { dex.swap(amount)? }?;
        require(received >= min_out, ERR_SLIPPAGE);
        return ok(received);
    }
}
```

```clarity
(define-public (swap (amount uint) (min-out uint))
  (let ((received (try! (restrict-assets? tx-sender ((with-stx amount)) (try! (contract-call? .dex swap amount))))))
    (asserts! (>= received min-out) ERR_SLIPPAGE)
    (ok received)))
```

The body keeps the identities of the call: `tx.sender` is still the caller. Only the outflows of `p` are watched; what leaves another principal, the contract included, is not.

## The value of the block

An `as contract` or `restrict assets` block is a `Result<T, uint>`, where `T` is the type of the value of the body. The result says whether the allowances held:

| When | The block gives | What the body did |
|---|---|---|
| The body ends within the allowances | `ok(v)`, `v` the value of the body, `true` when it ends with `;`, a response included ([below](#the-end-of-the-body)) | Kept |
| An allowance is exceeded | `err(i)`, `i` the index of the first exceeded allowance, from 0 | Undone: transfers, writes, events |
| An asset leaves that no allowance covers | `err(128)` | Undone |
| The body leaves the function, with `?`, `require`, `?? return` or a guard | Nothing: the function returns the exit value | Kept by the block, and undone if a public function then returns `err` |

The result is handled like any other: `?` passes the index on as the function's error, `?? return e` replaces it with an error of the contract, and `match` reads it. No event reports a violation, so this result is its only trace. Leaving it unhandled is an error:

<!-- lucid program Vault.luc
contract Vault {
    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        // Pays `to` from the balance of the contract.
        as contract with stx(amount) { stx.transfer(amount, contract.self, to)? };
        return ok(true);
    }
}
-->
```text
Vault.luc:4:9: error: ignored result: this block returns a Result<T, uint> that says whether the allocations were respected; handle it with `?`, `?? return e`, `match` or `let _ = … ;`
 4 |         as contract with stx(amount) { stx.transfer(amount, contract.self, to)? };
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

An exit from the body goes through the check of the allowances too. If one is already exceeded when the body leaves the function, or aborts on an `x!`, Clarity undoes the body, drops the exit or the abort, and the block gives `err(i)`: the function goes on after the block. Handling the value of the block covers that case as well.

## The end of the body

The body is ordinary Lucid, but its value is the value of the block, not the result of the function: a body that ends with `v` gives `ok(v)`, and it cannot end with `return`. Before the end, a guard, `require`, `x?` and `x ?? return e` leave the function as anywhere else ([Guards in `as contract`](control-flow.md#guards-in-as-contract)).

<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        let paid = as contract with stx(amount) {
            return stx.transfer(amount, contract.self, to);
        } ?? return ERR_LIMIT;
        return ok(paid);
    }
}
-->
```text
Vault.luc:9:13: error: return is not accepted at the end of the body of `as contract` or `restrict assets`: the value of the body is wrapped in ok(…) and does not leave the function. Write the value of the body without return. To leave the function from the body: a guard `if c { return e; }`, require(c, e), x? or x ?? return e
 9 |             return stx.transfer(amount, contract.self, to);
   |             ^^^^^^
```

A body that ends with a response, the transfer or the call that it makes last, gives that response as its value: the block is a `Result<Result<T, E>, uint>`, `ok(r)` with `r` the response of the body when the allowances held, and `err(i)` when one was exceeded. The two errors stay apart: a transfer of 0 µSTX at the end of the body gives `ok(err(3))`, the first allowance exceeded `err(0)`. Most bodies end with `?`, `stx.transfer(…)?`, so that the error of the transfer leaves the function and the block is a `Result<bool, uint>`. Reading the response serves a function that returns what a call answered:

```lucid
contract Relay {
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        // What the transfer answered, or ERR_LIMIT when more than `amount` leaves.
        let paid = as contract with stx(amount) { stx.transfer(amount, contract.self, to) }
            ?? return ERR_LIMIT;
        return paid;
    }
}
```

```clarity
(define-public (pay (amount uint) (to principal))
  (let ((paid (unwrap-panic (unwrap! (as-contract? ((with-stx amount)) (some (stx-transfer? amount current-contract to))) ERR_LIMIT))))
    paid))
```

Clarity refuses a response in the body of `as-contract?` and `restrict-assets?`, the last expression included: the compiler carries it out of the block as an optional, `(some r)`, and takes it back with `unwrap-panic`, which cannot abort there. Under `?`, `!` and `?? return e`, the operator applies to the block, then `unwrap-panic`, as above; anywhere else, a `match` gives the `Result<Result<T, E>, uint>`. The same holds in `restrict assets`, where the body often ends with the call that the block watches.

When the `?` at the end of the body is forgotten, the response is still there one step further, where the block is read, and the compiler says where it comes from:

<!-- lucid program Vault.luc
contract Vault {
    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        // Pays `to` from the balance of the contract.
        as contract with stx(amount) { stx.transfer(amount, contract.self, to) }?;
        return ok(true);
    }
}
-->
```text
Vault.luc:4:9: error: ignored response: this statement returns a Result<bool, uint> that nothing handles. Clarity refuses a response left in the middle of a block: handle it with `?`, `?? return e`, `!`, `match` or `let _ = …;`. The body of `as contract` ends with a response, which the block gives as its value: to propagate its error, end the body with `stx.transfer(…)?`
 4 |         as contract with stx(amount) { stx.transfer(amount, contract.self, to) }?;
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```
