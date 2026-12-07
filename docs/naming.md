# Naming: a Lucid name, a Clarity name

Every contract is written with Lucid names and publishes Clarity names in kebab-case. Names are written in snake_case, and the conversion is automatic, without directive or backticks: each `_` becomes `-`, and nothing else. Since v0.11, a name has one spelling only: a reference repeats exactly the spelling of its declaration, the standard library is written in snake_case, and `@name("…")` publishes another name when needed. A capital letter in a name, which would change the published name, is an error that gives the spelling to use (see [A capital letter is an error](#a-capital-letter-is-an-error)).

Migrating from v0.10 or earlier: see [Migration notes](migration.md#naming).

```lucid
contract Vault {
    const ERR_UNKNOWN_ACCOUNT = err(404u);
    state last_deposit_id: uint = 0u;
    map account_records: Map<principal, { total_deposited: uint, last_deposit_id: uint }>;
    fungible vault_share: Token;

    public fn deposit_for(account_owner: principal, deposit_amount: uint): Result<uint, uint> {
        let next_id = last_deposit_id + 1u;
        vault_share.mint(deposit_amount, account_owner)?;
        account_records[account_owner] = { total_deposited: deposit_amount, last_deposit_id: next_id };
        last_deposit_id = next_id;
        return ok(next_id);
    }
}
```

```clarity
(define-constant ERR_UNKNOWN_ACCOUNT (err u404))
(define-data-var last-deposit-id uint u0)
(define-map account-records principal { total-deposited: uint, last-deposit-id: uint })
(define-fungible-token vault-share)

(define-public (deposit-for (account-owner principal) (deposit-amount uint))
  (let ((next-id (+ (var-get last-deposit-id) u1)))
    (try! (ft-mint? vault-share deposit-amount account-owner))
    (map-set account-records account-owner { total-deposited: deposit-amount, last-deposit-id: next-id })
    (var-set last-deposit-id next-id)
    (ok next-id)))
```

## Three classes of names

| Class | Positions | Form | Clarity name |
|---|---|---|---|
| Constant | `const` | `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*`: `ERR_NOT_FOUND`, `WALLET_1`, `OWNER` | As written, the convention of Clarity and Clarinet |
| Type name | `struct`, `type` alias (v0.12), trait alias (`import { reader as Reader } from .traits;`), struct and type alias imported under `as`, `contract` label | PascalCase, without `_`: `Quote`, `Sip010Trait`, `T`; one capital per word for the `contract` label (`NftMarket`) | Never emitted for a struct or a type alias; as written in `use-trait` for a trait alias; the `contract` label gives the deployment name of a contract compiled alone (see [Deployment name](#deployment-name)) |
| Any other name | Functions, parameters, `state`, maps, tokens, fields, bindings, `interface` and its methods, a contract imported by name (`import coin from .clarity_coin;`, never emitted) | snake_case, `[a-z][a-z0-9]*(_[a-z0-9]+)*`: lowercase letters, digits and a single `_` between two words; starts with a letter; no trailing `_` and no `__`. A leading `_` marks an ignored binding (`_total_due`) | Converted: each `_` becomes `-` |

The three classes are read from the case: all capitals for a constant, an initial capital for a type, lowercase for everything else, with `_` separating words everywhere. This is the case triplet of Rust. A constant and another name are never confused: all capitals are reserved for constants, and the conversion produces only lowercase letters. A trait alias is emitted as written: converted, the alias `Reader` would become `reader`, already taken in `tests/stdlib/Stdlib.luc` by the parameter `reader: Trait<Reader>`. The Clarinet 4.2 linter reports these aliases (`case_trait`, "trait names should be kebab-case"), a lint that `lucidc` does not relay ([Lints of Clarinet](warnings.md#lints-of-clarinet)); this is the only deliberate deviation, with no effect on the ABI.

A name outside its form is refused at its position, with the spelling to use:

<!-- lucid program Vault.luc
contract Vault {
    // Names in camelCase, as in a Clarity contract written by hand.
    state total: uint = 0;

    readonly fn getNFTById(id: uint): uint { return id; }
}
-->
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
<!-- lucid program Vault.luc
contract Vault {
    state total: uint = 0;

    // A field of a parameter.
    readonly fn f(): uint { return total; }

    readonly fn g(): uint { return 1; }

    readonly fn h(e: { Raw_Field: uint }): uint { return e.Raw_Field; }
}
-->
<!-- lucid program Vault.luc
contract vault {
}
-->
```text
Vault.luc:5:17: error: `getNFTById`: capital letter in a name. Names are written in snake_case: write `get_nft_by_id` (→ get-nft-by-id); for another published name, @name("…")
 5 |     readonly fn getNFTById(id: uint): uint { return id; }
   |                 ^^^^^^^^^^
Vault.luc:6:11: error: constant `max_supply` is written MAX_SUPPLY: it is published as written (Clarity/Clarinet convention)
 6 |     const max_supply = 1u;
   |           ^^^^^^^^^^
Vault.luc:8:13: error: `TOTAL`: all capitals are reserved for constants; write `total`
 8 |         let TOTAL = one;
   |             ^^^^^
Vault.luc:9:24: error: `Raw_Field`: capital letter in a name. Names are written in snake_case: write `raw_field` (→ raw-field)
 9 |     readonly fn h(e: { Raw_Field: uint }): uint { return e.Raw_Field; }
   |                        ^^^^^^^^^
Vault.luc:1:10: error: contract `vault` is written in PascalCase: `Vault` (deployed as `vault` without --contract-name)
 1 | contract vault {
   |          ^^^^^
```

## Conversion rule

1. each `_` between two words becomes a hyphen;
2. a leading `_`, which marks a binding ignored on purpose, becomes a trailing `_` (see [The `_` prefix](#the-_-prefix-a-binding-ignored-on-purpose)).

Nothing else: a digit stays where it is written, attached to a word or a word on its own; an acronym is written in lowercase, like any word; a one-letter word is a word like any other.

| Lucid name | Clarity name |
|---|---|
| `get_balance` | `get-balance` |
| `last_id` | `last-id` |
| `to_print` | `to-print` |
| `get_uri`, `token_id`, `get_nft_by_id` | `get-uri`, `token-id`, `get-nft-by-id` |
| `sip010_trait` | `sip010-trait` |
| `sip_010_trait` | `sip-010-trait` |
| `get_pool_v_1_2` | `get-pool-v-1-2` |
| `get_x_coordinate`, `swap_x_for_y` | `get-x-coordinate`, `swap-x-for-y` |
| `v2_pool`, `pool_v2` | `v2-pool`, `pool-v2` |
| `sha256_hash`, `to_uint128`, `amount1`, `amount_1`, `x2y` | `sha256-hash`, `to-uint128`, `amount1`, `amount-1`, `x2y` |
| `_total_due`, `_memo` (ignored bindings) | `total-due_`, `memo_` |
| `ERR_NOT_FOUND`, `WALLET_1` (constants) | `ERR_NOT_FOUND`, `WALLET_1` |
| `ClarityCoin` (`contract` label) | `clarity-coin` (deployment name) |
| `getBalance`, `getNFTById`, `tokenURI`, `lastId` | refused: write `get_balance`, `get_nft_by_id`, `token_uri`, `last_id` |
| `TOTAL` other than for a constant | refused: write `total` |
| `total_`, `a__b` | refused |

The conversion has an inverse, character for character: each Clarity name `[a-z][a-z0-9]*(-[a-z0-9]+)*`, followed or not by a `_`, has one Lucid spelling and only one, where each `-` becomes `_` (`get-x-coordinate` ← `get_x_coordinate`, `total-due_` ← `_total_due`), and each constant is written as is. The Rust tests check this on 9,840 generated Clarity names, on nearly 11,000 generated Lucid spellings (1,720 valid, each the only one to publish its name; the others refused with a valid spelling) and on the 390 actual names of the eight corpus contracts and their dependencies: 330 have a Lucid spelling; the other 60 (`ERR-AUTH`, `BNS-V2`, `Megapont-Ape-Club`) do not and go through `@name` or backticks.

In a `clarity { … }` or `clarity<T> { … }` block, the text is Clarity: Clarity names are written there (`last-deposit-id`, `deposit-for`).

## A capital letter is an error

One principle decides between naming diagnostics: a spelling that changes the published name, or makes it ambiguous, is an error. A capital letter in a name other than a constant or a type is one: the `_` ↔ `-` conversion cannot write it in Clarity, and guessing it would change the ABI without warning (would `getNFTById` publish `get-nft-by-id` or `get-n-f-t-by-id`?). There is therefore no style warning: a name has one spelling only. The `non-camel-case` warning of step 11a, which reported snake_case when Lucid was written in camelCase, no longer exists (see [Migration notes](migration.md#naming)).

The error gives the exact spelling: the words of the name, split at camelCase humps and at runs of capitals, in lowercase, joined by `_`. An acronym becomes a word: `getBalance` → `get_balance`, `getNFTById` → `get_nft_by_id`, `tokenURI` → `token_uri`, `lastId` → `last_id`, `NFTs` → `nfts`. It applies to a declaration, which can also publish another name with `@name`, as well as to a reference:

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
    struct Entry { owner_id: principal }
    readonly fn owner(entry: Entry): principal {
        return entry.ownerId;
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    readonly fn f(who: principal): uint { return coin.balanceOf(who); }
    fungible coin: Token;
}
-->
<!-- lucid program Client.luc
contract Client {
    readonly fn raw(): uint {
        return .legacy_oracle.getRawValue().`Raw_Field`;
    }
}
-->
```text
Vault.luc:5:17: error: `getNFTById`: capital letter in a name. Names are written in snake_case: write `get_nft_by_id` (→ get-nft-by-id); for another published name, @name("…")
 5 |     readonly fn getNFTById(id: uint): uint { return id; }
   |                 ^^^^^^^^^^
Vault.luc:6:36: error: `lastId`: capital letter in a name. Names are written in snake_case: write `last_id` (→ last-id)
 6 |     readonly fn f(): uint { return lastId; }
   |                                    ^^^^^^
Vault.luc:4:22: error: `ownerId`: capital letter in a name, which is written in snake_case; close actual name: owner-id; write `owner_id`
 4 |         return entry.ownerId;
   |                      ^^^^^^^
Vault.luc:2:55: error: `coin.balanceOf`: write `coin.balance_of` (the standard library is written one way only, in snake_case)
 2 |     readonly fn f(who: principal): uint { return coin.balanceOf(who); }
   |                                                       ^^^^^^^^^
Client.luc:3:31: error: `getRawValue`: capital letter in a name, which is written in snake_case; close actual name: getRawValue; write `` `getRawValue` ``
 3 |         return .legacy_oracle.getRawValue().`Raw_Field`;
   |                               ^^^^^^^^^^^
```

On an external name (method, field, trait, contract), the message names the close actual name: an actual name in kebab-case is written in snake_case, an actual name that has capitals between backticks. The standard library has its own message (see below); after `clarity::`, the primitive is written as in the Clarity documentation, each `-` turned into `_`: `` `clarity::bitAnd`: … write `clarity::bit_and` ``.

## A reference repeats the declared spelling

A variable declared `last_id` is written `last_id`, everywhere. `lastId` is refused (capital letter), as are `LAST_ID` and `Last_id`; the comparison that ignores case and separators now only serves the suggestion. The same holds for functions, maps, tokens, traits, parameters, bindings, and for fields declared in Lucid. The `inexact-reference` warning of v0.9 has become this error.

<!-- lucid program Vault.luc
contract Vault {
    // A state variable, and a reference with another case.
    state total: uint = 0;

    // `Total` starts with a capital: neither a constant nor a declared type.
    readonly fn f(): uint { return Total; }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    // A state variable, and a reference in capitals.
    state total: uint = 0;

    readonly fn f(): uint {
        let one = 1u;
        // `TOTAL` has the form of a constant.

        return TOTAL + one;
    }
}
-->
```text
Vault.luc:6:36: error: `Total` is not declared; close name: state variable `total` (line 3); write `total`
 6 |     readonly fn f(): uint { return Total; }
   |                                    ^^^^^
Vault.luc:9:16: error: `TOTAL` is not declared; close name: state variable `total` (line 3); write `total`
 9 |         return TOTAL + one;
   |                ^^^^^
```

The particular resolution order of v0.8, which looked for a constant under the exact spelling before anything else, is gone: `OWNER` is a constant by its form, `owner` another name.

**Standard library.** The roots (`stx.`, `block.`, `chain.`, `contract.`, `tx.`, and since v0.14 `secp256k1.`, `secp256r1.`, `ed25519.`, `bitcoin.`, `principal.`), the value methods, the token and map methods, the allocations, the token parameter and the qualified natives are written in snake_case, one way only: `balance_of`, `burn_height`, `index_of`, `as_max_len`, `all_assets_unsafe`, `max_supply`, `clarity::bit_and`. `coin.balanceOf(who)` is refused: `` `coin.balanceOf`: write `coin.balance_of` (the standard library is written one way only, in snake_case) ``.

**Backticks.** `` `name` `` designates only a name that has no Lucid spelling: an actual name with a capital letter (`` `getRawValue` ``) or a `_` (`` `error_code` ``, which the spelling `error_code` would publish as `error-code`), with a hyphen in capitals (`` `ERR-AUTH` ``), a `?`, a `/` or an operator (`` clarity::`sha512/256` ``), or a word of the language (`` x.`principal` ``). A name that has one is written without them:

<!-- lucid program Vault.luc
contract Vault {
    state last_id: uint = 0;

    // A name that has a Lucid spelling is written without backticks.
    readonly fn f(): uint {
        let one = 1u;
        return `last-id` + one;
    }
}
-->
<!-- lucid program Vault.luc
contract Vault {
    state last_id: uint = 0;

    // A primitive that has a Lucid spelling is written without backticks.
    readonly fn f(x: uint): uint {
        let one = 1u;
        // Shift by one bit.

        return clarity::`bit-shift-left`(x, one);
    }
}
-->
```text
Vault.luc:7:16: error: `` `last-id` ``: backticks designate a name without a Lucid spelling; write `last_id`
 7 |         return `last-id` + one;
   |                ^^^^^^^^^
Vault.luc:9:25: error: `` clarity::`bit-shift-left` ``: backticks designate a name without a Lucid spelling; write `clarity::bit_shift_left`
 9 |         return clarity::`bit-shift-left`(x, one);
   |                         ^^^^^^^^^^^^^^^^
```

Backticks no longer declare a name, except on a struct or tuple field, which keeps them (`` { `Raw_Field`: uint } ``): to publish a chosen name, use `@name("…")`.

## The `_` prefix: a binding ignored on purpose

A leading `_` marks a value that is not meant to be read. It tells the reader, and the `unused-binding` warning, that this is intended. It is written on a `let`, a `match` or `if let` binder, and a parameter of a function; it is published as a suffix: `_total_due` becomes `total-due_`, `_memo` becomes `memo_`. Clarity refuses a name that starts with `_`, accepts `x_`, and `x_` is distinct from `x`: `_total` and `total` can therefore coexist. `_` alone binds nothing; the produced Clarity receives a reserved name in its place (`lucid-unused-0`).

```lucid fragment
let _ = coin.mint(1, to);                           // response ignored explicitly
let _receipt = coin.mint(2, to);                    // (let (… (receipt_ (ft-mint? coin u2 to))) …)
match r { ok(_value) => true, err(_) => false }     // binders required by match, not read
private fn record(_memo: Buff<34>?, amount: uint): uint { … }
public fn transfer(_amount: uint, _sender: principal, _recipient: principal, _memo: Buff<34>?): Result<bool, uint> { … }
```

A binding marked ignored is not read: `` `_receipt` is marked ignored: remove the `_` from its declaration (line 4) to read it ``. Since v0.14, a parameter of a `public` or `readonly` function takes the prefix too, and its name in the ABI is the one written: `_memo` publishes `memo_`, as on a private function, which is how a SIP-010 `transfer` that always refuses keeps the names of its original, `(amount_ uint) (sender_ principal) (recipient_ principal) (memo_ (optional (buff 34)))`. Until v0.13 it was refused, and such a function took one `@name("amount_")` per parameter. `unused-binding` never reports a parameter, prefixed or not. A function, a variable or a field does not take a leading `_`, and a trailing `_` stays refused everywhere: `memo_` is written `_memo`, so that each Clarity name has one Lucid spelling.

## `@name("…")`: publishing another name

`@name("…")` is placed before a published declaration (`fn`, `state`, `map`, `fungible`, `nonfungible`, `const`) or before a function parameter. It sets the Clarity name; references always use the Lucid name, and the Clarity uses the published name everywhere, the string of an allocation included. It is the way to keep an ABI that is not in kebab-case, or to publish a name that no Lucid spelling gives:

```lucid
@name("Megapont-Ape-Club") nonfungible megapont_ape_club: Token<uint>;
@name("ERR-NOT-AUTHORIZED") const ERR_NOT_AUTHORIZED = err(401);

private fn calculate_accrued_interest(@name("principal") loan_principal: uint, start_block: uint): Result<uint, uint> {
    return ok(loan_principal * start_block);
}
public fn give(id: uint, to: principal): Result<bool, uint> {
    require(megapont_ape_club.owner_of(id) == some(contract.self), ERR_NOT_AUTHORIZED);
    return as contract with nft(megapont_ape_club, [id]) { megapont_ape_club.transfer(id, contract.self, to)? };
}
```

```clarity
(define-non-fungible-token Megapont-Ape-Club uint)

(define-constant ERR-NOT-AUTHORIZED (err u401))

(define-private (calculate-accrued-interest (principal uint) (start-block uint))
  (ok (* principal start-block)))

(define-public (give (id uint) (to principal))
  (begin
    (asserts! (is-eq (nft-get-owner? Megapont-Ape-Club id) (some current-contract)) ERR-NOT-AUTHORIZED)
    (as-contract? ((with-nft current-contract "Megapont-Ape-Club" (list id))) (try! (nft-transfer? Megapont-Ape-Club id current-contract to)))))
```

The published name is a Clarity identifier (`[a-zA-Z][a-zA-Z0-9_!?+<>=/*-]*`, 128 bytes at most), neither a native function nor a keyword, and it does not repeat the conversion of the Lucid name (`@name("last-id") state last_id` is refused as redundant). Collisions are checked on both names: the published name and the conversion of the Lucid name both belong to their declaration. A reference to the published name is refused and names the declaration:

<!-- lucid program Vault.luc
contract Vault {
    @name("Megapont-Ape-Club") nonfungible megapont_ape_club: Token<uint>;
    readonly fn owner(id: uint): principal? {
        return `Megapont-Ape-Club`.owner_of(id);
    }
}
-->
```text
Vault.luc:4:16: error: `` `Megapont-Ape-Club` ``: the token `megapont_ape_club` (line 2) publishes this name, but a reference repeats its Lucid name: write `megapont_ape_club`
 4 |         return `Megapont-Ape-Club`.owner_of(id);
   |                ^^^^^^^^^^^^^^^^^^^
```

`@name` combines with `@allow`, in any order. It is not written before `contract` (the deployment name comes from the manifest or from `--contract-name`), nor yet on a field, which keeps its backticks.

## Contracts, traits and external methods

An external name (contract, trait, method, field of a Clarity type, definition of a `clarity` block) is designated by the Lucid spelling whose conversion is exactly its actual name: `get_balance` designates `get-balance`. The actual names are those known at compile time: contracts of the project (`contracts` of the manifest), dependencies (`dependencies`, or `--dep`), their public and readonly functions, their traits and the methods of these traits.

```lucid fragment
import { sip-010-trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
import coin from .clarity_coin;

…
public fn pay(ft: Trait<Fungible>, id: uint, quote: Quote, buyer: principal): Result<bool, uint> {
    require(ft.get_balance(buyer)? >= quote.price, err(1u));           // (contract-call? ft get-balance buyer)
    coin.transfer(quote.price, buyer, quote.seller, none)?;            // (contract-call? .clarity-coin transfer …)
    return .collectible.settle_sale(id, quote, buyer);                 // (contract-call? .collectible settle-sale …)
}
```

| Reference | Resolved against | Example |
|---|---|---|
| Contract `.name` or `'ADDRESS.name`, in an expression or an import | Contracts of the project and dependencies of the same address | `.clarity_coin` → `.clarity-coin`; `.clarity-coin` and `.BNS-V2` as written |
| Trait imported from a contract (`import { trait as T } from .contract;`), or of a `contract::trait` path in `implements` | Traits defined by that contract | `sip_010_trait` → `sip-010-trait` |
| Method of a static call `.contract.method(…)` or `coin.method(…)`, `coin` imported by name | Public and readonly functions of the contract | `get_bns_info` → `get-bns-info` |
| Method called on a `Trait<I>` parameter | Methods of the trait `I` (imported, or `interface` of the contract) | `ft.get_balance(who)` → `get-balance` |

- **The conversion gives an actual name**: it is emitted. A method of an `interface` of the contract, declared in Lucid, repeats its spelling.
- **Otherwise**: a Lucid error at the position of the name, with the closest actual name and how to write it. The actual name `getRawValue`, which no spelling gives, is written between backticks (message below). Likewise `.bns_v2` does not designate `.BNS-V2`: `` unknown contract `bns_v2` (`bns-v2`): … close actual name: BNS-V2; write `.BNS-V2` ``.

<!-- lucid program Client.luc
contract Client {
    readonly fn raw(): uint {
        return .legacy_oracle.getRawValue().`Raw_Field`;
    }
}
-->
```text
Client.luc:3:31: error: `getRawValue`: capital letter in a name, which is written in snake_case; close actual name: getRawValue; write `` `getRawValue` ``
 3 |         return .legacy_oracle.getRawValue().`Raw_Field`;
   |                               ^^^^^^^^^^^
```

The ambiguity of v0.8 (`get-owner` and `getOwner` in the same contract) is gone: `get_owner` designates `get-owner`, `` `getOwner` `` the other. Paths are read with their hyphens, as in Clarity: `.clarity-coin`, `.BNS-V2`, `'SP3FB….sip-010-trait-ft-standard::sip-010-trait`. A name written with its hyphens is an exact Clarity name.

**Names unknown at compile time.** When the compiler does not know the set of names, it applies the conversion (or keeps as written a name written with hyphens) and lets Clarinet decide. This is the case for:

- a published contract `'ADDRESS.name` that is neither declared as a dependency nor known to the compiler (since v0.15, the boot contracts and the sBTC contracts that Clarinet provides are known: [The contracts that Clarinet provides](contracts.md#the-contracts-that-clarinet-provides)), its traits and its methods;
- a contract principal used as a plain value, for example `contract.caller == .marketplace`, unless a known contract differs from its conversion only by case or separators: `.bns_v2` is then refused;
- a trait declared by `use-trait` in a `clarity` block, or a dependency whose file is not readable.

A capital letter remains refused in these three cases: an unknown name is written in snake_case, or between backticks.

A contract of the same deployer that is **imported**, called, or whose trait is imported, must be part of the project: otherwise the compiler reports it. Importing a contract by name is the way to have a contract principal used as a value checked: `contract.caller == .marketplace` stays unchecked, `import marketplace from .marketplace;` is refused, at the import, if no known contract has that name, and `contract.caller == marketplace` is then checked.

A contract call is written on four receivers only: a `.contract` or `'ADDRESS.contract` literal, a contract imported by name (`import coin from .clarity_coin;` then `coin.transfer(…)`, which is the literal), a `Trait<I>` parameter (or a `let same = ft;` that renames it), and a constant initialised with a contract literal (`const COIN = .clarity_coin;` then `COIN.transfer(…)`, dynamic for Clarity). In all four cases the method is resolved against the actual names. On any other value, `x.method(…)` is a value method of the standard library, and an unknown method is a Lucid error: previously it silently became a `contract-call?`.

## Collisions detected before Clarinet

Clarity has only one namespace per contract and allows no shadowing. The compiler therefore checks names itself, at the position of the faulty name. Two distinct snake_case spellings never give the same Clarity name; a collision comes from a repeated name, from a name published by `@name` or from a definition of a `clarity` block:

| Case | Message |
|---|---|
| Two declarations of the contract give the same Clarity name | ``Vault.luc:3:17: error: `balance` (line 2) and `get_balance` give the same Clarity name `get-balance`; rename one of the two declarations`` |
| A name published by `@name` is already taken | ``@name("total"): `total` is already the name of the state variable `total` (line 2)`` |
| Two fields or two parameters | ``duplicate field or parameter `last_id` ``; with `@name`: ``duplicate field or parameter: `a` and `b` give the same Clarity name `b`; rename one of them`` |
| Two bindings visible at the same place | ``duplicate binding `my_val` `` |
| A parameter or a binding takes the name of a declaration of the contract | ``the binding `total` takes the Clarity name `total`, already held by the state variable `total` (line 2). Clarity forbids shadowing a definition of the contract: rename the binding`` |
| The name is a native function or a keyword of Clarity | ``Vault.luc:2:17: error: `is_ok` becomes `is-ok`, a name reserved by Clarity (native function): the deployment would fail; rename the declaration`` |
| A Lucid keyword in name position | `` `principal` is a Lucid keyword, not a name. To publish `principal`, write @name("principal") before the parameter, which takes a Lucid name: for example `@name("principal") principal_value` ``. `type`, `state` and `from` are not concerned: they are words only where a declaration or an import expects them, and names everywhere else (`state` and `from` since v0.14), a field `from`, a parameter `state`, as the ABIs of deployed contracts have them |
| A name imported twice, or a declaration under the name of an import (v0.12) | `` duplicate import `Quote`: the name is already imported (line 1); import it under another name with `as` ``; `` `ERR_AUTH` takes the Clarity name `ERR_AUTH`, already held by the imported constant `ERR_AUTH` (line 1); rename the declaration, or import `ERR_AUTH` under another name with `as` `` |
| A parameter or a binding named like a contract imported by name (v0.12) | `` the parameter `coin` takes the name of the imported contract `coin` (line 1), which a reference could not tell from it: rename the parameter `` |
| A declaration, a parameter, a binding or an imported contract bears the name of a context root: `tx`, `contract`, `stx`, `block`, `chain`, and since v0.14 `secp256k1`, `secp256r1`, `ed25519`, `bitcoin` (`principal` is a keyword) | `` `block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height, block.info(height).property, block.tenure_info(height).property, block.burn_info(burn_height).property); rename the binding ``; on a parameter or a published declaration, since v0.14, the `@name` that keeps the name in the ABI: `` `tx` is a reserved root of Lucid (tx.sender, tx.sponsor), not a name. To publish `tx`, write @name("tx") before the parameter, which takes a Lucid name: for example `@name("tx") tx_value` `` |
| A declaration, a parameter, a binding or an imported contract bears the name of a function of the standard library (v0.12): `from_consensus_buff`, `to_consensus_buff` | `` `to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the binding ``; on a parameter or a published declaration, the `@name` that publishes it, as for a root |
| External reference not found | `` `get_asset_prise` becomes `get-asset-prise`, absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price` `` |
| Called contract absent from the project | `` unknown contract `legacy_oracles` (`legacy-oracles`): neither a contract of the project nor a dependency of this name; close actual name: legacy-oracle; write `.legacy_oracle`. A dependency is declared with --dep NAME=file.clar or in `dependencies` of the manifest `` |

**Native names.** The reserved names are the native functions and keywords of the [primitives.json](../src/primitives.json) registry, all versions together: `is_ok`, `is_some`, `to_uint`, `len`, `list`, `get`, `fold`, `sha256`, `tx_sender`… The refusal remains, because the deployment would fail (`NameAlreadyUsed`), and the message suggests a name for the most common ones: `len` → `length`, `list` → `items`, `get` → `value`, `fold` → `total`, `print` → `message`, `sha256` → `digest`. `@name` cannot help when the published name itself is native: ``@name("len"): `len` is a name reserved by Clarity (native function), which no definition can take: the deployment would fail, and @name cannot help. Choose another published name``. The check covers everything a contract defines or binds: declarations, parameters, `let`, `match` and `if let` binders, `interface` methods, constants and names published by `@name` included. Without it, Clarinet accepts a `match` binder named `get` and the call fails at run time. Tuple fields are not concerned: `{ list: 1u, is_ok: true }` is valid.

## Deployment name

Without `--contract-name`, a contract compiled alone is deployed under the name of its `contract` label, converted: a `-` before each capital that does not open the label, then everything in lowercase. `contract ClarityCoin` gives `clarity-coin` (`claritycoin` until v0.7), `contract Sip010Token` gives `sip010-token`. The label is written like a type name, in PascalCase, with one capital per word so that this conversion is exact: `contract clarity_coin` and `contract NFTMarket` are refused with the spelling `ClarityCoin` or `NftMarket`, like a name between backticks. In project mode, the name comes from the manifest.
