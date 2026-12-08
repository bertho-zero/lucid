# Contracts, imports and traits

A Lucid source file starts with its imports, then holds one `contract`, or only structs, type aliases and constants, for other files to import: such a file is a module. A file shares its structs, type aliases and constants with the files that import them; a deployed contract is imported by its name, with the traits it defines; `implements` stands in the header of the contract. Contracts call each other statically, by name, or dynamically through trait parameters. The rules below are summarised from the [specification](../SPEC.md); the examples are files of this repository.

## A contract

`contract Token { … }` is a source envelope: the label names the source, not the deployed contract. The deployment name comes from the `name` of the contract in [`lucid.json`](project.md), or from `--contract-name` for a contract compiled alone; failing that, it is the label, written in PascalCase, converted (`contract ClarityCoin` deploys as `clarity-coin`). See [SPEC.md, section 3](../SPEC.md#3-core-grammar) and [Naming](naming.md).

Each declaration of the contract publishes one Clarity definition, under the converted name of its Lucid name (or the name given by `@name("…")`):

| Lucid declaration | Clarity |
|---|---|
| `public fn`, `readonly fn`, `private fn` | `define-public`, `define-read-only`, `define-private` |
| `const X = e;` | `define-constant` |
| `state x: T = e;` | `define-data-var` |
| `map m: Map<K, V>;` | `define-map` |
| `fungible n: Token(max_supply: cap);`, `nonfungible n: Token<ID>;` | `define-fungible-token`, `define-non-fungible-token` |
| `struct S { … }` | Nothing: the struct is expanded to a Clarity tuple at each use |
| `interface i { fn m(…): T; }` | `define-trait` |
| `clarity { … }` | The Clarity forms, as written |

The header and the imports, at the top of the file, publish the rest:

| Lucid | Clarity |
|---|---|
| `contract X implements Sip010 {`, `contract X implements .traits::reader {` | `impl-trait`, first in the contract |
| `import { sip_010_trait as Sip010 } from 'SP….sip-010-trait-ft-standard;` | `use-trait`, when a type of the contract names `Sip010` |
| `import { ERR_X, Quote } from "./types/Sale.luc";` | `define-constant` for each constant, copied; nothing for a struct or a type alias |
| `import coin from .clarity_coin;` | Nothing: each use of `coin` is the contract literal `.clarity-coin` |

A public function returns a `Result`. A `readonly` function can read the state; its whole body, its helpers and its inter-contract calls must satisfy the read-only checker of the epoch, and no assignment is written in it. A private function can write when it is called from a context that allows writing. See [SPEC.md, section 4](../SPEC.md#4-types-identities-and-effects).

### Comments

`//` starts a comment that runs to the end of the line; `/* … */` is a block comment, which can span several lines. Since v0.12, block comments nest, as in Rust: a `/*` inside a comment opens another one, closed by its own `*/`. Commenting out code that already holds a block comment keeps it whole:

```lucid
contract Vault {
    // The balance of `who`, in µSTX.
    readonly fn balance(who: principal): uint {
        return stx.balance_of(who);
    }

    /*
    readonly fn old_balance(who: principal): uint {
        return stx.balance_of(who); /* before the cap */
    }
    */
}
```

Inside a block comment, `//` and `"` are plain text; inside a string, `/*` and `//` are characters of the string. Comments are not copied to the produced Clarity. A comment of three slashes, `///`, documents the declaration that follows it, and a project may publish it as a `;;` comment: see [Documenting a contract](documentation.md). A `*/` outside a comment is refused (`` `*/` outside a comment: no `/*` is open here ``). An unterminated block comment is reported at its first `/*`; when it contains another `/*`, the message names the last one. Here, the `/*` of `src/*.luc` opens a comment, which the `*/` closes, and the first comment stays open:

```lucid error
contract Vault {
    /* Sources: src/*.luc
    readonly fn f(): uint { return 1u; }
    */
}
```

```text
Vault.luc:2:5: error: unterminated comment: comments nest, and the `/*` at line 2, column 20 opens a comment inside this one; each `/*` needs its own `*/`
 2 |     /* Sources: src/*.luc
   |     ^
```

### Commas

A list that a parenthesis, a bracket or a brace closes can end with a comma, so that a list written one item per line ends like its other lines: the arguments of a call, the parameters of a function or of an interface method, `require(c, e,)`, `@allow(a, b,)`, list and tuple literals, struct fields, import items, the arguments of an allowance and the arms of a `match` (since v0.13 for the arguments, the parameters, `require`, `from_consensus_buff` and `@allow`). The comma changes nothing in the Clarity:

```lucid
contract Escrow {
    const ERR_ZERO = err(100);

    struct Deposit { beneficiary: principal, amount: uint, release_height: uint }
    map deposits: Map<principal, Deposit>;

    public fn deposit_for_release(
        beneficiary: principal,
        amount: uint,
        release_height: uint,
    ): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        stx.transfer(amount, tx.sender, contract.self)?;
        deposits[tx.sender] = {
            beneficiary: beneficiary,
            amount: amount,
            release_height: release_height,
        };
        return ok(true);
    }

    readonly fn deposit_of(owner: principal): Deposit? {
        return deposits[owner];
    }
}
```

```clarity
(define-public (deposit-for-release (beneficiary principal) (amount uint) (release-height uint))
  (begin
    (asserts! (> amount u0) ERR_ZERO)
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set deposits tx-sender { beneficiary: beneficiary, amount: amount, release-height: release-height })
    (ok true)))
```

A list that no bracket closes takes no final comma (`implements A, B`, the allowances after `with`), nor do the arguments of a type between angle brackets, whose number is fixed (`Map<K, V>`, `Result<T, E>`); an empty item, `f(,)` or `f(a,,)`, is refused.

## Imports

Since v0.12, a single import mechanism, in the manner of TypeScript, at the top of the file, before `contract`:

```lucid fragment
import { Range, ERR_ZERO_PRICE as ERR_PRICE } from "./types/Errors.luc";
import coin from .clarity_coin;
import oracle, { price_source as PriceSource } from .oracle;
import { nft_trait as NftTrait } from 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait;

contract Market implements NftTrait {
    …
}
```

- **A path between double quotes is a file**, resolved from the folder of the importing file: its structs, type aliases and constants are imported by name, at compile time ([below](#modules-sharing-structs-and-constants)).
- **A contract path is a deployed contract**, `.name` for a contract of the same deployer, `'ADDRESS.name` for a published one. `import coin from .clarity_coin;` names the contract `coin` in the file; `{ … }` imports the traits it defines, each under a type name ([Calling another contract](#calling-another-contract), [Traits](#traits)). Both can be combined: `import oracle, { price_source as PriceSource } from .oracle;`.
- `as` gives a local name, of the class of what it names ([Naming](naming.md#three-classes-of-names)): a struct, a type alias or a trait alias in PascalCase, a constant in capitals; an imported contract is named in snake_case. A trait always takes one, its actual name being in kebab-case: `import { sip_010_trait as Sip010 } from …`; the trait is written in snake_case or with its hyphens, `sip-010-trait`.

A file and a contract are imported once, all their names in one import; a name is bound once, and it cannot be declared again in the file. Each of these is refused at its position, as are the imports written after a declaration:

<!-- lucid program Market.luc
import { Quote } from "./types/Sale.luc";
import { Quote as Offer } from "./types/Sale.luc";
contract Market {
}
-->
<!-- lucid program Market.luc
import { reader as Quote } from .traits;
import { Quote } from "./types/Sale.luc";
contract Market {
}
-->
<!-- lucid program Market.luc
import service from .service;
contract Market {
    // A parameter named like the imported contract.
    readonly fn f(service: principal): bool { return true; }
}
-->
<!-- lucid program Market.luc
contract Market {
    // Imports come first.

    import { Quote } from "./types/Sale.luc";
}
-->
```text
Market.luc:2:1: error: duplicate import: "./types/Sale.luc" is already imported (line 1); add the names to that import
 2 | import { Quote as Offer } from "./types/Sale.luc";
   | ^^^^^^
Market.luc:2:10: error: duplicate import `Quote`: the name is already imported (line 1); import it under another name with `as`
 2 | import { Quote } from "./types/Sale.luc";
   |          ^^^^^
Market.luc:4:19: error: the parameter `service` takes the name of the imported contract `service` (line 1), which a reference could not tell from it: rename the parameter
 4 |     readonly fn f(service: principal): bool { return true; }
   |                   ^^^^^^^
Market.luc:1:8: warning[unused-import]: `service` is imported and never used; remove it from the import
 1 | import service from .service;
   |        ^^^^^^^
Market.luc:4:5: error: imports are written at the top of the file, before `contract`
 4 |     import { Quote } from "./types/Sale.luc";
   |     ^^^^^^
```

An imported name that the file never uses gets the warning `unused-import` ([Warnings](warnings.md)): `` `Quote` is imported and never used; remove it from the import ``. A trait named only by `implements` or in a `clarity` block is used. `@allow(unused-import)` is written before the import, or before `contract` for the whole file.

The forms of v0.11 are refused, with the new one ([Migration notes](migration.md#from-v011-to-v012)):

<!-- lucid program Market.luc
contract Market {
    use Fungible from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard::sip-010-trait;
}
-->
<!-- lucid program Market.luc
contract Market {
    implements .traits::reader;
}
-->
<!-- lucid program Market.luc
contract Market {
    import type { Quote } from "./types/Sale.luc";
}
-->
<!-- lucid program Sale.luc
module Sale {
    struct Quote { seller: principal, price: uint }
}
-->
```text
Market.luc:2:5: error: `use` is replaced by an import at the top of the file since v0.12: `import { sip-010-trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;`, before `contract`
 2 |     use Fungible from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard::sip-010-trait;
   |     ^^^
Market.luc:2:5: error: `implements` is written in the header of the contract since v0.12: `contract Market implements .traits::reader {`
 2 |     implements .traits::reader;
   |     ^^^^^^^^^^
Market.luc:2:5: error: `import type` is written `import` since v0.12, at the top of the file: `import { Quote } from "./types/Sale.luc";`
 2 |     import type { Quote } from "./types/Sale.luc";
   |     ^^^^^^
Sale.luc:1:1: error: `module` no longer exists since v0.12: a file without `contract` is a module. Write its structs and constants at the top level of the file, without `module … {` and its closing `}`
 1 | module Sale {
   | ^^^^^^
```

## Modules: sharing structs and constants

Any `.luc` file can be imported. A file without `contract`, a module, holds only structs, type aliases and constants, for other files; a contract file shares its own as well. A type alias (`type Memo = Buff<34>?;`, v0.12, see [Type aliases](types.md#type-aliases)) is imported like a struct and replaced by its type in the importing contract; one that holds a `Trait<I>` is not shared. The collection publishes an offer, and the marketplace accepts that offer at purchase. Its price, seller and revision are defined together in [Sale.luc](../examples/types/Sale.luc):

```lucid file=types/Sale.luc
// The terms of a sale, shared by the collection and the marketplace: a file without `contract`
// is a module, whose structs and constants other files import.
struct Quote { seller: principal, price: uint, revision: uint }
```

[Collectible.luc](../examples/Collectible.luc) and [Marketplace.luc](../examples/Marketplace.luc) import it at their top:

```lucid fragment
import { Quote } from "./types/Sale.luc";
```

The compiler expands `Quote` to a Clarity tuple at each use; in [examples/clarity/marketplace.clar](../examples/clarity/marketplace.clar), the parameter `quote: Quote` of `buy` becomes `(quote { seller: principal, price: uint, revision: uint })`. The module stays a source file: only contracts appear in `lucid.json`. The same import works when a contract is compiled alone. A file can itself import structs, type aliases and constants to define its own; these imports stay local, a file shares only what it declares. Import cycles and recursive structs produce a diagnostic (`import cycle: Market.luc → types/Sale.luc → types/Money.luc → types/Sale.luc`, ``recursive struct `Node` ``).

**Constants.** A constant is shared when its value is fixed, the same wherever it is evaluated: literals, `ok`, `err`, `some`, `none`, tuples, lists, principals, and operators on such constants, including the fields of a tuple. Each contract that imports it receives a copy, `(define-constant NAME value)`, before its own declarations, with the constants its value names, in the order of their dependencies:

```lucid file=types/Errors.luc
// types/Errors.luc: error codes and limits shared by the contracts of a project.
struct Range { low: uint, high: uint }

const BASE = 400u;
const ERR_ZERO_PRICE = err(BASE + 1u);
const ERR_OUT_OF_RANGE = err(BASE + 2u);
const PRICES: Range = { low: 1, high: 1_000_000 };
```

```lucid file=Shop.luc
import { Range, PRICES, ERR_ZERO_PRICE, ERR_OUT_OF_RANGE as ERR_RANGE } from "./types/Errors.luc";

contract Shop {
    readonly fn accepts(price: uint, range: Range): bool {
        return price >= range.low && price <= range.high;
    }

    public fn quote(price: uint): Result<uint, uint> {
        require(price > 0, ERR_ZERO_PRICE);
        require(accepts(price, PRICES), ERR_RANGE);
        return ok(price);
    }
}
```

```clarity
(define-constant PRICES { low: u1, high: u1000000 })

(define-constant BASE u400)

(define-constant ERR_ZERO_PRICE (err (+ BASE u1)))

(define-constant ERR_RANGE (err (+ BASE u2)))

(define-read-only (accepts (price uint) (range { low: uint, high: uint }))
  (and (>= price (get low range)) (<= price (get high range))))
```

A copied constant is evaluated at the deployment of each contract that imports it, and frozen there: changing the module changes the contracts compiled afterwards, never one already deployed. `BASE`, which the imported constants use, is copied under its name without being in the scope of the source: `Shop` cannot read it, and cannot declare a `BASE` of its own, unless it imports it, under another name if needed (`import { BASE as ERROR_BASE, … }`):

<!-- lucid program Market.luc
import { ERR_ZERO_PRICE } from "./types/Errors.luc";
contract Market {
    // A constant named like the one that the import copies.
    const BASE = 1u;
}
-->
```text
Market.luc:4:11: error: `BASE` takes the Clarity name `BASE`, already held by the constant `BASE` of `Errors.luc` (line 4), copied because the imported constant `ERR_ZERO_PRICE` uses it; rename the declaration, or import `BASE` under another name with `as`
 4 |     const BASE = 1u;
   |           ^^^^
Market.luc:1:10: warning[unused-import]: `ERR_ZERO_PRICE` is imported and never used; remove it from the import
 1 | import { ERR_ZERO_PRICE } from "./types/Errors.luc";
   |          ^^^^^^^^^^^^^^
```

**The type of a shared constant does not depend on the importer.** Since v0.9, an integer literal written without a suffix is an `int`, unless its context wants a `uint`, and the uses of a constant without annotation are part of that context: `const ERR_X = err(7);` is `(err u7)` in a contract that returns it from a `Result<bool, uint>` function, `(err 7)` in another. Copied into two contracts, the same constant would get two types. An imported constant therefore gives the type of its literals: a `u` suffix (`err(7u)`), or an annotation, which fixes every literal of the value and which no use changes (`const PRICES: Range = { low: 1, … }`). A literal without either is refused at the import, rather than typed by its file alone, where `err(7)` would silently become an `int` error code. Here, two more constants of `types/Errors.luc`, `const OWNER = tx.sender;` (line 8) and `const LOOSE = err(7);` (line 9), are imported:

<!-- lucid file types/Errors.luc
// types/Errors.luc: error codes and limits shared by the contracts of a project.
struct Range { low: uint, high: uint }

const BASE = 400u;
const ERR_ZERO_PRICE = err(BASE + 1u);
const ERR_OUT_OF_RANGE = err(BASE + 2u);
const PRICES: Range = { low: 1, high: 1_000_000 };
const OWNER = tx.sender;
const LOOSE = err(7);
-->
<!-- lucid program Market.luc
import { LOOSE } from "./types/Errors.luc";
contract Market {
}
-->
<!-- lucid program Market.luc
import { OWNER } from "./types/Errors.luc";
contract Market {
}
-->
```text
Market.luc:1:10: error: constant `LOOSE` of "./types/Errors.luc" (line 9) has an integer literal without a suffix, `7`: a shared constant gives the type of its literals, which would otherwise come from the uses in each file that imports it. Write `7u` for a uint, or annotate the constant with its type (`const LOOSE: … = …`)
 1 | import { LOOSE } from "./types/Errors.luc";
   |          ^^^^^
Market.luc:1:10: error: constant `OWNER` of "./types/Errors.luc" cannot be imported: its value is not fixed: `tx.sender` (line 8) depends on the contract, the transaction or the block that evaluates it. A constant is shared when its value is made of literals, `ok`, `err`, `some`, `none`, tuples, lists, principals and operators on such constants
 1 | import { OWNER } from "./types/Errors.luc";
   |          ^^^^^
```

Functions, state variables, maps, tokens and traits are never imported from a file: they belong to a deployed contract, which is imported by name and called.

<!-- lucid program Market.luc
import { quote } from "./Shop.luc";
contract Market {
}
-->
```text
Market.luc:1:10: error: `quote` is a function of "./Shop.luc": a file shares its structs and its constants; a function, a variable, a map or a token belongs to a deployed contract: import the contract, `import name from .contract;`, and call it
 1 | import { quote } from "./Shop.luc";
   |          ^^^^^
```

The grammar is in [SPEC.md, section 3](../SPEC.md#3-core-grammar).

## Calling another contract

A contract imported by name is a receiver of calls and a value: each use of its name is the contract literal, resolved against the actual names of the contracts of the project and of the dependencies. [Marketplace.luc](../examples/Marketplace.luc) pays with Clarity Coin, then asks the collection to deliver:

```lucid fragment
import { Quote } from "./types/Sale.luc";
import coin from .clarity_coin;
import collectible from .collectible;

contract Marketplace {
    …
        coin.transfer(quote.price, buyer, quote.seller, none)?;
        return collectible.settle_sale(id, quote, buyer);
```

```clarity
(try! (contract-call? .clarity-coin transfer (get price quote) buyer (get seller quote) none))
(contract-call? .collectible settle-sale id quote buyer)
```

The literal can still be written at each use, `.clarity_coin.transfer(…)`, with the same Clarity; so can `tx.sender == coin`, `(is-eq tx-sender .clarity-coin)`, and a contract given to a `Trait<I>` parameter, `pay(coin)`, `(pay .clarity-coin)`. A contract of the same deployer that is imported, called, or whose trait is imported, must be known: a contract of the project (`contracts` of the manifest) or a dependency (`dependencies` of the manifest, or `--dep NAME=file.clar`, or `--dep NAME=File.luc` for a contract written in Lucid, compiled with the input). Its absence is an error, at the position of the name:

<!-- lucid program Consumer.luc without=service
import { reader as Reader } from .traits;
import service from .service;

contract Consumer {
    public fn read_service(): Result<uint, uint> { return service.read_value(7); }
}
-->
```text
Consumer.luc:2:22: error: unknown contract `service`: neither a contract of the project nor a dependency of this name; available names: consumer, traits. A dependency is declared with --dep NAME=file.clar or in `dependencies` of the manifest
 2 | import service from .service;
   |                      ^^^^^^^
Consumer.luc:1:20: warning[unused-import]: `Reader` is imported and never used; remove it from the import
 1 | import { reader as Reader } from .traits;
   |                    ^^^^^^
```

How dependencies are declared, including Clarity contracts already deployed in an earlier version, is described in [Building a project](project.md#dependencies). How a Lucid spelling designates an actual name of another contract (`.clarity_coin` for `.clarity-coin`, backticks for a name with no Lucid spelling such as `` `getRawValue` ``) is described in [Naming](naming.md#contracts-traits-and-external-methods).

**From a `readonly` function**, an imported contract can be called when the function it calls is read-only: the call is written with the literal, which Clarity reads as static. A constant that holds a contract literal, `const ORACLE = .oracle;`, is still accepted, and `ORACLE.price(1)` gives `(contract-call? ORACLE price u1)`; but Clarity takes a name there for a trait, whose call is dynamic and counts as a write, whatever the function called. The compiler refuses such a call in a `readonly` function and gives the import ([Read-only functions](types.md#read-only-functions-what-clarity-counts-as-a-write)).

The type checker types the call ([SPEC.md, "Typing rules"](../SPEC.md#typing-rules-v09), **External calls**): a function of a Lucid contract of the same project has the inferred type of its body, the called contract being typed before the caller; for a Clarity dependency, the parameters are read from its declaration, the result of a public function is a response with unknown sides, and that of a read-only function is unknown, unless the interface of the contract is kept beside its source (v0.15, [Dependencies](project.md#dependencies)), which gives the result of each function.

### The contracts that Clarinet provides

The compiler knows the contracts that Clarinet resolves without any declaration (v0.15): the 14 boot contracts, `bns`, `cost-voting`, `costs` to `costs-4`, `lockup`, `pox` to `pox-5`, `signers` and `signers-voting`, at the mainnet boot address `SP000000000000000000002Q6VF78` and at the testnet one `ST000000000000000000002AMW42H`, and the three sBTC contracts that Clarinet embeds, `sbtc-token`, `sbtc-registry` and `sbtc-deposit`, at `SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4`. A source imports them by their identifier, and nothing declares them: their functions, with the parameters and the result of each, their tokens and their traits are known, as those of a contract of the project are. A literal next to a result is typed by it, a misspelt function or a missing argument is refused at its position, and a lone `x?` in a branch takes the form of hand-written Clarity ([Control flow](control-flow.md#what-the-compiler-produces)):

```lucid
import pox_5 from 'SP000000000000000000002Q6VF78.pox-5;
import sbtc_token from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token;

contract Pool {
    readonly fn bond_spacing(): uint {
        let first = pox_5.bond_period_to_burn_height(0);
        let second = pox_5.bond_period_to_burn_height(1);
        return second - first;
    }

    public fn deposit(sats: uint): Result<bool, uint> {
        if sats > 0 {
            sbtc_token.transfer(sats, tx.sender, contract.self, none)?;
        }
        return ok(true);
    }
}
```

```clarity
(define-read-only (bond-spacing)
  (let ((first (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u0))
        (second (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u1)))
    (- second first)))

(define-public (deposit (sats uint))
  (begin
    (if (> sats u0)
      (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer sats tx-sender current-contract none))
      true)
    (ok true)))
```

Their interfaces are in [src/contracts.json](../src/contracts.json), generated from the Clarinet SDK that the tests pin (4.2.0) by [tests/contracts.mjs](../tests/contracts.mjs), which the continuous integration runs to compare them: names and types only, no code. Another contract deployed at one of these addresses, such as `sbtc-withdrawal`, is a dependency like any other, which `lucidc deps add` fetches ([Building a project](project.md#dependencies)); a dependency named after a contract the compiler knows is refused, since Clarinet provides it. The compiler also ships the traits of SIP-009, SIP-010 and SIP-013, which Clarinet does not embed: they are imported the same way, with no dependency, and the compiler gives Clarinet their sources ([Building a project](project.md#dependencies)). A source names these contracts by their mainnet ids, which Clarinet replaces when it deploys on testnet ([Deploying on testnet](testnet.md)).

## Traits

A trait is declared with `interface`, imported from the contract that defines it under an alias, and implemented with `implements` in the header of the contract. The alias is a type name, in PascalCase, emitted as written; like any imported name, it is bound once in the file: a struct or a type alias of that name is refused (`` `Reader` is already the name of the imported trait `Reader` (line 1), which `Trait<Reader>` names; rename the struct ``). A parameter of type `Trait<I>` receives any contract that implements the trait `I`, and a method call on it is a dynamic `contract-call?`.

```lucid file=Traits.luc
contract Traits {
    interface reader {
        fn read_value(q: uint): Result<uint, uint>;
    }
}
```

```clarity
(define-trait reader ((read-value (uint) (response uint uint))))
```

```lucid file=Service.luc
import { reader as Reader } from .traits;

contract Service implements Reader {
    public fn read_value(q: uint): Result<uint, uint> {
        return ok(q * 2);
    }
}
```

```clarity
(impl-trait .traits.reader)

(define-public (read-value (q uint))
  (ok (* q u2)))
```

```lucid
import { reader as Reader } from .traits;
import service from .service;

contract Consumer {
    public fn read_from(target: Trait<Reader>): Result<uint, uint> {
        return target.read_value(7);
    }

    public fn read_service(): Result<uint, uint> {
        return service.read_value(7);
    }

    readonly fn source_of(target: Trait<Reader>): principal {
        return contract.of(target);
    }
}
```

```clarity
(use-trait Reader .traits.reader)

(define-public (read-from (target <Reader>))
  (contract-call? target read-value u7))

(define-public (read-service)
  (contract-call? .service read-value u7))

(define-read-only (source-of (target <Reader>))
  (contract-of target))
```

These outputs come from compiling the three sources with `--dep traits=traits.clar` and, for the consumer, `--dep service=Service.luc`. The rules ([SPEC.md, section 5](../SPEC.md#5-ast-and-translation)):

- `interface` gives `define-trait`. Trait methods keep their ordered types and their response; their name is converted.
- `import { payments as Payments } from .traits;` gives `(use-trait Payments .traits.payments)` when a type of the contract names `Payments`, in Lucid (`Trait<Payments>`) or in a `clarity` block (`<Payments>`); an alias that only `implements` names gives none, as in `Service`. The alias is kept; the contract and the trait are resolved against the actual names, the trait written with its hyphens (`sip-010-trait`) or in snake_case.
- `contract X implements Payments, .other::trait {` gives one `(impl-trait …)` per trait, first in the contract: an imported alias, or the path of the trait, `contract::trait`, as `implements` was written until v0.11 (`'SP3FB….sip-010-trait-ft-standard::sip-010-trait`).
- `Trait<I>` is written `<I>` in Clarity. A `Trait<I>` parameter admits a `Trait<I>` value or a contract (literal or imported), and Clarinet checks that the contract implements the trait; it does not admit just any `principal`.
- `.other.pay(x)` and `other.pay(x)`, with `import other from .other;`, give `(contract-call? .other pay L(x))`; `target.pay(x)`, with `target: Trait<I>`, gives `(contract-call? target pay L(x))`. Two other receivers are contracts: a binding `let same = target;` that renames a `Trait<I>` parameter, and a constant initialised with a contract literal (`const COIN = .clarity_coin;`), whose call emits `(contract-call? COIN pay L(x))`. Any other receiver is a value, and `x.m(…)` on a value must be a value method of the [standard library](stdlib.md); it is never lowered to `contract-call?`.
- A method of a trait parameter is resolved against the methods of the trait `I`, and has the signature of its declaration.
- `contract.of(t)` gives `(contract-of t)`, of type `principal`: `t` is the name of a `Trait<I>` parameter, or of a binding that renames it, because the target reads a trait reference, not a value.

[AssetReader.luc](../examples/AssetReader.luc) takes two contracts as parameters, one per SIP trait, and reads a balance and an owner through them:

```lucid
import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
import { nft_trait as Collectible } from 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait;

/// Reads assets through their traits: the balance of a holder in any SIP-010 token, and the owner
/// of an NFT of any SIP-009 collection.
contract AssetReader {
    /// What [inspect] reads.
    struct Position {
        /// The balance of the holder in the token.
        balance: uint,
        /// The owner of the NFT, `none` when the NFT does not exist.
        owner: principal?,
    }

    /// Reads the balance of [who] in [ft] and the owner of NFT [id] in [nft]. An error of either
    /// contract is returned as it is.
    ///
    /// @param ft A SIP-010 token.
    /// @param nft A SIP-009 collection.
    /// @param who The holder whose balance is read.
    /// @param id The NFT whose owner is read.
    public fn inspect(
        ft: Trait<Fungible>,
        nft: Trait<Collectible>,
        who: principal,
        id: uint,
    ): Result<Position, uint> {
        return match ft.get_balance(who) {
            err(reason) => err(reason),
            ok(amount) => {
                let owner = nft.get_owner(id)?;
                ok({ balance: amount, owner: owner })
            },
        };
    }
}
```

```clarity
(use-trait Fungible 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)

(use-trait Collectible 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.nft-trait)

(define-public (inspect (ft <Fungible>) (nft <Collectible>) (who principal) (id uint))
  (match (contract-call? ft get-balance who)
    amount
    (let ((owner (try! (contract-call? nft get-owner id))))
      (ok { balance: amount, owner: owner }))
    reason
    (err reason)))
```

[ClarityCoin.luc](../examples/ClarityCoin.luc) and [Collectible.luc](../examples/Collectible.luc) import the SIP-010 and SIP-009 traits and implement them in their header, `contract ClarityCoin implements Sip010 {`. The compiler ships these traits, as published, with no dependency to declare ([Building a project](project.md#dependencies)).

Calls are resolved statically: call cycles and incompatible traits produce a diagnostic.
