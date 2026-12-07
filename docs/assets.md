# Asset outflows: `as contract`, `restrict assets` and `burn`

Added in v0.8, for Clarity 4 and later. A contract that pays from its own balance writes `as contract`, and the list of what may leave follows `with`. The body is ordinary Lucid: statements, guards `if c { return e; }` (since step 11c of v0.11), `require`, `?`, `??`, contract calls.

```lucid
contract Vault {
    const ERR_NOT_OWNER = err(100u);
    const ERR_LIMIT = err(101u);
    const OWNER = tx.sender;

    fungible vault_share: Token;
    state paid: uint = 0u;

    // The contract pays `amount` µSTX and burns as many shares: nothing else can leave.
    public fn redeem(amount: uint, recipient: principal): Result<uint, uint> {
        require(tx.sender == OWNER, ERR_NOT_OWNER);
        as contract with stx(amount), ft(vault_share, amount) {
            stx.transfer(amount, tx.sender, recipient)?;
            vault_share.burn(amount, tx.sender)?;
            paid += amount;
        } ?? return ERR_LIMIT;
        return ok(paid);
    }

    // The caller cannot lose more than `amount` µSTX in the call to the third-party contract.
    public fn swap(amount: uint): Result<uint, uint> {
        let received = restrict assets of tx.sender with stx(amount) {
            .dex.swap(amount)?
        }?;
        return ok(received);
    }
}
```

```clarity
(define-public (redeem (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq tx-sender OWNER) ERR_NOT_OWNER)
    (unwrap! (as-contract? ((with-stx amount) (with-ft current-contract "vault-share" amount))
        (try! (stx-transfer? amount tx-sender recipient))
        (try! (ft-burn? vault-share amount tx-sender))
        (var-set paid (+ (var-get paid) amount))
        true) ERR_LIMIT)
    (ok (var-get paid))))

(define-public (swap (amount uint))
  (let ((received (try! (restrict-assets? tx-sender ((with-stx amount)) (try! (contract-call? .dex swap amount))))))
    (ok received)))
```

| Lucid form | Generated Clarity form | Clarity |
|---|---|---:|
| `as contract with a, b { body }` | `(as-contract? (a b) body…)` | 4 |
| `as contract { body }` | `(as-contract? () body…)`: nothing may leave | 4 |
| `restrict assets of owner with a, b { body }` | `(restrict-assets? owner (a b) body…)` | 4 |
| `restrict assets of owner { body }` | `(restrict-assets? owner () body…)` | 4 |
| `coin.burn(amount, owner)` for a `fungible` token of the contract | `(ft-burn? coin amount owner)` | 1 |
| `art.burn(id, owner)` for a `nonfungible` token of the contract | `(nft-burn? art id owner)` | 1 |

| Allocation | Clarity form | Clarity | What is allowed |
|---|---|---:|---|
| `stx(amount)` | `(with-stx amount)` | 4 | Outflow of at most `amount` µSTX, transfers and burns combined |
| `ft(contract, name, amount)` | `(with-ft contract name amount)` | 4 | At most `amount` units of the fungible token `name` defined by `contract`. `name` is the Clarity name of the token, or `"*"` for a cap per token of that contract. |
| `ft(token, amount)` | `(with-ft current-contract "token" amount)` | 4 | The same, for a `fungible` token declared in this contract: the compiler writes its Clarity name |
| `nft(contract, name, ids)` | `(with-nft contract name ids)` | 4 | The NFTs of `name` whose identifier is in the list `ids` (at most 128). `"*"` covers every collection of the contract. |
| `nft(token, ids)` | `(with-nft current-contract "token" ids)` | 4 | The same, for a `nonfungible` token declared in this contract |
| `staking(amount)` | `(with-staking amount)` | 6 | Staking (PoX) of at most `amount` µSTX |
| `pox` | `(with-pox)` | 6 | The PoX actions that modify a position |
| `stacking(amount)` | `(with-stacking amount)` | 4 and 5 | Former name of `staking`. Refused in Clarity 7, with the name to use. |
| `all_assets_unsafe` | `(with-all-assets-unsafe)` | 4 | **Everything**, without limit. Alone in the list, and only with `as contract`. |

> **`all_assets_unsafe` removes all protection.** The code run in the body, including any contract it calls, can then drain the contract of its STX, its tokens and its NFTs. Write it only if the called contract is fixed or checked by other means (a list of approved contracts, for example), and prefer allocations with explicit amounts whenever possible. The word is long on purpose: it must stand out on review.

## The value of the block

The block is an expression of type `Result<T, uint>`, where `T` is the type of the value of the body.

| Situation | Value of the block | Effects of the body |
|---|---|---|
| The body completes and the outflows respect the allocations | `ok(v)`, `v` being the last expression of the body (`true` if the body ends with a `;`) | Kept |
| An allocation is exceeded | `err(i)`, `i` being the index of the first exceeded allocation in the list, starting from 0 | **All rolled back**: transfers, writes, events |
| An asset leaves without any allocation covering it | `err(128u)` | All rolled back |
| The body exits the function (`?`, `require`, `?? return`, guard) | None: the enclosing function returns the exit value | Kept by the block, then subject to the ordinary rule (rolled back if a public function returns `err`) |

The result is handled like any `Result`: `…}?` propagates the index as the error (the error type of the function must be `uint`), `…} ?? return ERR_LIMIT` replaces it with an error of the contract, `match` and `let r = …;` keep it, `let _ = …;` ignores it explicitly. Ignoring it is a compilation error. In simnet, the violation produces no event: only `err(i)` reports it.

Three rules come directly from Clarity and were checked in simnet at epoch 4.1:

- **The body does not end with a response.** Clarity wraps the value in `ok(…)` itself and refuses a response at that place: write `stx.transfer(…)?`, not `stx.transfer(…)`, and `true`, not `ok(true)`. The type checker reports it as soon as the value of the body is of type `Result`, whatever its form: `ok(…)`, a transfer, a function that returns a `Result`, an `if` whose branches return one. A call whose result is not a response, for example a readonly function of another contract that returns a `uint`, may end the body.
- **`return` does not end the body.** The value of the body is not the result of the function: it is a block whose value is read, and no Clarity form would honour "`return` exits the function" at its end. Before the end, a guard `if c { return e; }`, `require(c, e)`, `x?` and `x ?? return e` are accepted there and do exit the enclosing function, as everywhere else (since step 11c for the guard, see [Control flow](control-flow.md)).
- **An exit from the body goes through the allocation check.** If an allocation is already exceeded when the body exits the function, or if the body aborts on an `x!`, Clarity rolls back the body, drops the exit and gives the block the value `err(i)`: the function continues after the block. Handling the result of the block therefore also covers this case.

In the body of `as contract`, `tx.sender` and `contract.caller` both designate the contract. To pay the caller, read its identity before the block: `let recipient = tx.sender;`. The body of `restrict assets` keeps the identities of the call. The owner of `restrict assets`, then the allocations, are evaluated once, in order, before the body and outside its context.

Allocations are independent caps: two `stx(…)` amount to the smaller of the two, and every asset that leaves must be covered by at least one. Only the outflows of the watched owner count, not what it receives nor what it creates with `mint`. A list holds at most 128 allocations. `as contract` and `restrict assets` are reserved words only together: `as` and `restrict` alone remain ordinary names.

Compiler diagnostics, at the faulty position:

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
<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        let paid = as contract with stx(amount) {
            ok(true)
        } ?? return ERR_LIMIT;
        return ok(paid);
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        as contract with stx(amount) { stx.transfer(amount, contract.self, to)? };
        return ok(true);
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        as contract with stx(amount), all_assets_unsafe { stx.transfer(amount, contract.self, to)? }?;
        return ok(true);
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        as contract with stacking(amount) { stx.transfer(amount, contract.self, to)? }?;
        return ok(true);
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    fungible vault_share: Token;
    const ERR_LIMIT = err(101);

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        // Pays `to` from the balance of the contract.
        as contract with stx(amount), ft(contract.self, "vault_share", amount) { vault_share.burn(amount, contract.self)? }?;
        return ok(true);
    }
}
-->
```text
Vault.luc:9:13: error: return is not accepted at the end of the body of `as contract` or `restrict assets`: the value of the body is wrapped in ok(…) and does not leave the function. Write the value of the body without return. To leave the function from the body: a guard `if c { return e; }`, require(c, e), x? or x ?? return e
 9 |             return stx.transfer(amount, contract.self, to);
   |             ^^^^^^
Vault.luc:9:13: error: the body of `as contract` cannot end with a response, but it ends with `ok(…)`. Clarity already wraps its value: a body that ends with `v` gives `ok(v)`, of type Result<T, uint>. Write the value alone, or handle the response with `?` or `?? return e`
 9 |             ok(true)
   |             ^^^^^^^^
Vault.luc:8:9: error: ignored result: this block returns a Result<T, uint> that says whether the allocations were respected; handle it with `?`, `?? return e`, `match` or `let _ = … ;`
 8 |         as contract with stx(amount) { stx.transfer(amount, contract.self, to)? };
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
Vault.luc:8:39: error: `all_assets_unsafe` allows everything and is used alone: remove the other allocations, or remove `all_assets_unsafe` so that they apply
 8 |         as contract with stx(amount), all_assets_unsafe { stx.transfer(amount, contract.self, to)? }?;
   |                                       ^^^^^^^^^^^^^^^^^
Vault.luc:8:39: warning[all-assets-unsafe]: `all_assets_unsafe` lets the block move out all the assets of the contract, without limit: the protection of `as contract` is gone. List the allocations (stx(…), ft(…), nft(…)); if this is intended, say so with `@allow(all-assets-unsafe)`
 8 |         as contract with stx(amount), all_assets_unsafe { stx.transfer(amount, contract.self, to)? }?;
   |                                       ^^^^^^^^^^^^^^^^^
Vault.luc:8:26: error: `stacking(amount)` (`with-stacking`) is unavailable in Clarity 7; since Clarity 6 the allocation is written `staking(amount)` (`with-staking`)
 8 |         as contract with stacking(amount) { stx.transfer(amount, contract.self, to)? }?;
   |                          ^^^^^^^^
Vault.luc:8:57: error: "vault_share" is not a fungible token of this contract (declared: vault-share). Write `ft(token, amount)` with the Lucid name of the token, or "*" for all
 8 |         as contract with stx(amount), ft(contract.self, "vault_share", amount) { vault_share.burn(amount, contract.self)? }?;
   |                                                         ^^^^^^^^^^^^^
```

The token name of **another** contract is not checked: `ft(.wrapped, "wrapped_token", n)` compiles, and if the token is called `wrapped-token` the allocation never applies (`err(128u)` at run time). A name that is not a Clarity name is refused at compile time; computed at run time, it aborts the transaction.
