# Naming

A name is written in snake_case and published in kebab-case, each `_` turned into `-`; `@name("…")` publishes another name where an existing interface needs it.

## Names in snake_case

Functions, parameters, variables, maps, tokens, fields and bindings are written in snake_case: lowercase letters and digits, with one `_` between two words. The Clarity name is the same with each `_` turned into `-`, and nothing else.

```lucid
contract Vault {
    state last_deposit_id: uint = 0;
    map deposit_totals: Map<principal, uint>;
    token vault_share: Fungible;

    public fn deposit_for(account_owner: principal, deposit_amount: uint): Result<uint, uint> {
        stx.transfer(deposit_amount, tx.sender, contract.self)?;
        vault_share.mint(deposit_amount, account_owner)?;
        deposit_totals[account_owner] = (deposit_totals[account_owner] ?? 0) + deposit_amount;
        last_deposit_id += 1;
        return ok(last_deposit_id);
    }
}
```

```clarity
(define-data-var last-deposit-id uint u0)

(define-map deposit-totals principal uint)

(define-fungible-token vault-share)

(define-public (deposit-for (account-owner principal) (deposit-amount uint))
  (begin
    (try! (stx-transfer? deposit-amount tx-sender current-contract))
    (try! (ft-mint? vault-share deposit-amount account-owner))
    (map-set deposit-totals account-owner (+ (default-to u0 (map-get? deposit-totals account-owner)) deposit-amount))
    (var-set last-deposit-id (+ (var-get last-deposit-id) u1))
    (ok (var-get last-deposit-id))))
```

A digit stays where it is written, and an acronym is a word like any other. To match a name that already exists, write each `-` of it as `_`:

| Lucid | Clarity |
|---|---|
| `get_nft_by_id` | `get-nft-by-id` |
| `sip_010_trait`, `sip010_trait` | `sip-010-trait`, `sip010-trait` |
| `amount_1`, `amount1` | `amount-1`, `amount1` |

A name cannot start with `u` and a digit, which Clarity reads as a number: `u2_share` would publish `u2-share`, and the deployment would fail. The compiler refuses such a name wherever it is declared, a field and `@name` included, and gives a spelling that Clarity reads as a name:

<!-- lucid program Vault.luc
contract Vault {
    readonly fn half(amount: uint): uint {
        let u2_share = amount / 2;
        return u2_share;
    }
}
-->
```text
Vault.luc:3:13: error: `u2_share` becomes `u2-share`, which is read by Clarity as a uint literal, `u` and a digit: the deployment would fail; rename the binding, for example `u_2_share`
 3 |         let u2_share = amount / 2;
   |             ^^^^^^^^
```

A name has one spelling. A capital letter would change the published name, so it is an error, where the name is declared or where it is read, and the message gives the spelling to write; the standard library is written in snake_case too, `coin.balance_of`:

<!-- lucid program Vault.luc
contract Vault {
    // Names in camelCase, as in a Clarity contract written by hand.
    state total: uint = 0;

    readonly fn getNFTById(id: uint): uint { return id; }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    // The state variable is declared in snake_case.
    state last_id: uint = 0;

    // A reference in camelCase.
    readonly fn f(): uint { return lastId; }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    readonly fn f(who: principal): uint { return coin.balanceOf(who); }
    token coin: Fungible;
}
-->
```text
Vault.luc:5:17: error: `getNFTById`: capital letter in a name. Names are written in snake_case: write `get_nft_by_id` (→ get-nft-by-id); for another published name, @name("…")
 5 |     readonly fn getNFTById(id: uint): uint { return id; }
   |                 ^^^^^^^^^^
Vault.luc:6:36: error: `lastId`: capital letter in a name. Names are written in snake_case: write `last_id` (→ last-id)
 6 |     readonly fn f(): uint { return lastId; }
   |                                    ^^^^^^
Vault.luc:2:55: error: `coin.balanceOf`: write `coin.balance_of` (the standard library is written one way only, in snake_case)
 2 |     readonly fn f(who: principal): uint { return coin.balanceOf(who); }
   |                                                       ^^^^^^^^^
```

In a `clarity { … }` block, the text is Clarity, and Clarity names are written there: `last-deposit-id`, `deposit-for`.

## Constants and type names

The case of a name tells its class. A constant is written in capitals, `ERR_NOT_FOUND`, and published as written, as Clarity contracts name their constants; so is a field in capitals, `{ MASK: uint }`, read `entry.MASK`. A type name is written in PascalCase: a struct, a type alias, a trait alias and the `contract` label. Everything else that the contract declares is in snake_case; a name of another contract is written as that contract publishes it ([Names of other contracts](#names-of-other-contracts)).

```lucid
contract Registry {
    const ERR_NOT_FOUND = err(404);

    struct Entry { owner: principal, created_at: uint }

    map entries: Map<uint, Entry>;

    public fn register(id: uint): Result<bool, uint> {
        entries[id] = { owner: tx.sender, created_at: block.height };
        return ok(true);
    }

    readonly fn entry_of(id: uint): Result<Entry, uint> {
        let entry = entries[id] ?? return ERR_NOT_FOUND;
        return ok(entry);
    }
}
```

```clarity
(define-constant ERR_NOT_FOUND (err u404))

(define-map entries uint { owner: principal, created-at: uint })
```

A struct is never published: the Clarity writes its tuple type wherever it stands, with its fields converted. All capitals are kept for constants, so that a constant and another name are never confused:

<!-- lucid program Vault.luc
contract Vault {
    // A constant in lowercase.
    state total: uint = 0;
    readonly fn f(): uint { return total; }

    const max_supply = 1u;
}
-->
<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    readonly fn f(): uint {
        // A binding in capitals.
        let one = 1;

        let TOTAL = one;
        return TOTAL;
    }
}
-->
```text
Vault.luc:6:11: error: constant `max_supply` is written MAX_SUPPLY: it is published as written (Clarity/Clarinet convention)
 6 |     const max_supply = 1u;
   |           ^^^^^^^^^^
Vault.luc:8:13: error: `TOTAL`: all capitals are reserved for constants; write `total`
 8 |         let TOTAL = one;
   |             ^^^^^
```

## `@name("…")`: publishing another name

`@name("…")` before a declaration or a parameter sets the name it publishes. Use it to keep an interface that is not in kebab-case, or a name that a Lucid spelling cannot give; the source keeps reading the Lucid name.

<!-- lucid context: public fn mint(id: uint): Result<bool, uint> { return megapont_ape_club.mint(id, contract.self); } -->
```lucid
@name("Megapont-Ape-Club") token megapont_ape_club: NonFungible<uint>;
@name("ERR-NOT-AUTHORIZED") const ERR_NOT_AUTHORIZED = err(401);

readonly fn accrued_interest(@name("principal") loan_principal: uint, rate: uint): uint {
    return loan_principal * rate / 10_000;
}

public fn give(id: uint, to: principal): Result<bool, uint> {
    require(megapont_ape_club.owner_of(id) == some(contract.self), ERR_NOT_AUTHORIZED);
    return as contract with nft(megapont_ape_club, [id]) {
        megapont_ape_club.transfer(id, contract.self, to)?
    };
}
```

```clarity
(define-non-fungible-token Megapont-Ape-Club uint)

(define-constant ERR-NOT-AUTHORIZED (err u401))

(define-read-only (accrued-interest (principal uint) (rate uint))
  (/ (* principal rate) u10000))

(define-public (give (id uint) (to principal))
  (begin
    (asserts! (is-eq (nft-get-owner? Megapont-Ape-Club id) (some current-contract)) ERR-NOT-AUTHORIZED)
    (as-contract? ((with-nft current-contract "Megapont-Ape-Club" (list id))) (try! (nft-transfer? Megapont-Ape-Club id current-contract to)))))
```

`@name` stands before a function, a `state`, a `map`, a token, a constant or a parameter; the Clarity uses the published name everywhere, the string of an allowance included. It is not written before `contract`, whose deployment name has [its own rule](#deployment-name), nor on a field: a field whose name has no Lucid spelling is written between backticks, `` { `Raw_Field`: uint } ``, `` entry.`Raw_Field` ``.

## The `_` prefix: a binding ignored on purpose

A leading `_` marks a parameter or a binding that is not meant to be read, and the `unused-binding` warning leaves it alone ([Warnings](warnings.md#unused-binding)). It is published as a suffix: `_memo` becomes `memo_`. A SIP-010 `transfer` that always refuses keeps the parameter names of the standard this way:

<!-- lucid context: const ERR_SOULBOUND = err(403); -->
```lucid
public fn transfer(
    _amount: uint,
    _sender: principal,
    _recipient: principal,
    _memo: Buff<34>?,
): Result<bool, uint> {
    return ERR_SOULBOUND;
}
```

```clarity
(define-public (transfer (amount_ uint) (sender_ principal) (recipient_ principal) (memo_ (optional (buff 34))))
  ERR_SOULBOUND)
```

The prefix goes on a parameter, a `let` and a binder of `match` or `if let`: `let _receipt = …;`, `err(_) => false`. `_` alone binds nothing. A binding marked ignored cannot be read: remove the `_` to read it. A function, a variable or a field takes no `_` prefix, and a trailing `_` is refused everywhere: `memo_` is written `_memo`.

## Names of other contracts

A contract, its functions and its traits are written as that contract publishes them, each `-` written `_`, since `-` is a minus: `.legacy_oracle` for `.legacy-oracle`, `get_asset_price` for `get-asset-price`. Capitals stay as they are, `.zvstBTC`, `getRawValue`: the name is not yours to publish, and the compiler checks that it exists. Backticks are only for a name that no spelling gives: `` `a_sum` ``, whose `_` would be read as a `-`, `` `slice?` ``, or a word of the language.

```lucid
contract Client {
    readonly fn asset_price(id: uint): Result<uint, uint> {
        return .legacy_oracle.get_asset_price(id);
    }

    readonly fn raw_value(): uint {
        return .legacy_oracle.getRawValue().`Raw_Field`;
    }
}
```

```clarity
(define-read-only (asset-price (id uint))
  (contract-call? .legacy-oracle get-asset-price id))

(define-read-only (raw-value)
  (get Raw_Field (contract-call? .legacy-oracle getRawValue)))
```

A field of the result follows the rule of fields: `` `Raw_Field` `` between backticks, a field in capitals as written, `.oracle.get_flags().L`.

The compiler checks each such name against the contracts it knows: those of the project, the dependencies, and the contracts that Clarinet provides. A name that matches none is refused, with the close one:

<!-- lucid program Client.luc
contract Client {
    readonly fn asset_price(id: uint): Result<uint, uint> {
        return .legacy_oracle.get_asset_prise(id);
    }
}
-->
```text
Client.luc:3:31: error: `get_asset_prise` becomes `get-asset-prise`, absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price`
 3 |         return .legacy_oracle.get_asset_prise(id);
   |                               ^^^^^^^^^^^^^^^
```

A path can also be written with its hyphens, as in Clarity: `.legacy-oracle`, `.BNS-V2`. Backticks are only for a name that has no Lucid spelling: `` `last-id` `` is refused, with `last_id` to write, and so is `` `getRawValue` ``, with `getRawValue`. A contract the compiler does not know, such as a principal compared as a value, `contract.caller == .marketplace`, goes to Clarinet unchecked; import it by name to have it checked ([Calling another contract](imports.md#calling-another-contract)).

## Collisions

Clarity gives a contract one namespace and allows no shadowing: a parameter or a binding cannot take the name of a declaration, and no name can be one of Clarity's own functions or keywords, such as `len`, `list`, `get` or `print`. Clarinet finds some of these only when the function runs; the compiler refuses all of them, at the name:

<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    public fn add(total: uint): Result<uint, uint> {
        let len = total + 1;
        return ok(len);
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    readonly fn count(list: List<uint, 10>): uint {
        return list.len();
    }
}
-->
```text
Vault.luc:4:19: error: the parameter `total` takes the Clarity name `total`, already held by the state variable `total` (line 2). Clarity forbids shadowing a definition of the contract: rename the parameter
 4 |     public fn add(total: uint): Result<uint, uint> {
   |                   ^^^^^
Vault.luc:4:23: error: `list` is a name reserved by Clarity (native function): the deployment would fail; rename the parameter, for example `items`
 4 |     readonly fn count(list: List<uint, 10>): uint {
   |                       ^^^^
```

The roots of the standard library, `tx`, `contract`, `stx`, `block`, `chain`, `secp256k1`, `secp256r1`, `ed25519` and `bitcoin`, are reserved in the same way, and so are the keywords of Lucid, such as `principal`. When an interface needs one of these names on a parameter, `@name("tx") tx_value` publishes it. A few words are keywords only in their place, and names elsewhere: `state`, `type` and `token` at the start of a declaration, `Fungible` and `NonFungible` after `token name:`.

One exception comes from Clarity 7: a public or readonly function may take a name that an earlier version of Clarity left free, such as `stx_account`, to implement the method of that name of a trait defined in that version, which the contract implements. The version of the trait's contract is the one of the `.json` beside it, which `lucidc deps add` writes. The contract cannot call that function, since Clarity reads `stx-account` there as the native function; other contracts call it through the trait.

## Deployment name

A contract of a project deploys under its `name` in [`lucid.json`](project.md#the-manifest). Compiled alone, it deploys under `--contract-name`, or else under its label converted: `contract ClarityCoin` deploys as `clarity-coin`, `contract Sip010Token` as `sip010-token`. The label has one capital per word so that the conversion is exact: `NftMarket`, not `NFTMarket`.

A deployment name has 1 to 40 bytes: an ASCII letter, then letters, digits, `-` and `_`. A longer one is refused, at the label when it comes from it; `--contract-name`, or `name` in the manifest, gives a shorter one.
