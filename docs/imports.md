# Imports and traits

Imports, at the top of a file, bring in the contracts it calls, the traits it uses and the structs, constants and functions that other files share; a trait lets a function take any contract that implements it.

## Imports

An import from a contract path, `.name` or `'ADDRESS.name`, brings in a deployed contract and the traits it defines. An import from a file path, between double quotes, brings in the structs, type aliases and constants of another source file, and the functions of a module. Imports come first, before `contract`:

```lucid fragment
import { Range, ERR_ZERO_PRICE as ERR_PRICE } from "./types/Errors.luc";
import coin from .clarity_coin;
import oracle, { price_source as PriceSource } from .oracle;
import { nft_trait as NftTrait } from 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait;

contract Market implements NftTrait {
    …
}
```

`as` gives a local name, of the same class as the name it replaces ([Constants and type names](naming.md#constants-and-type-names)): a constant in capitals, a struct or a trait in PascalCase. A trait always takes one, since its own name is in kebab-case. A file or a contract is imported once, with all its names, and a name is bound once in the file. An import that nothing uses gets the warning `unused-import`; `@allow(unused-import)` before the import keeps it.

## Calling another contract

`import name from .contract;` names a deployed contract in the file. `name.function(…)` calls one of its public or read-only functions, a `contract-call?` with the contract written out.

```lucid
import dex from .dex;
import oracle from .oracle;

contract Desk {
    readonly fn value_of(id: uint, quantity: uint): uint {
        return oracle.price(id) * quantity;
    }

    public fn sell(amount: uint): Result<uint, uint> {
        let received = dex.swap(amount)?;
        return ok(received);
    }
}
```

```clarity
(define-read-only (value-of (id uint) (quantity uint))
  (* (contract-call? .oracle price id) quantity))

(define-public (sell (amount uint))
  (let ((received (try! (contract-call? .dex swap amount))))
    (ok received)))
```

The contract must be known: a contract of the project, a dependency, or one that [Clarinet provides](#the-contracts-that-clarinet-provides); otherwise the import is refused at its name. A contract compiled alone declares its dependencies with `--dep NAME=file.clar` ([Dependencies](project.md#dependencies)). The literal can also be written at each use, `.dex.swap(amount)`, with the same Clarity, and the Lucid spelling designates the actual name, `.clarity_coin` for `.clarity-coin` ([Names of other contracts](naming.md#names-of-other-contracts)).

The compiler types each call. A function of a Lucid contract of the project has the types of its body. For a Clarity dependency, it reads the parameters, and the result types only when the interface of the contract is kept beside its source; without it, a literal next to the result may need its suffix, `10u` ([Integer literals](types.md#integer-literals)).

A `readonly` function calls another contract through its import. A constant that holds the contract, `const ORACLE = .oracle;`, gives a call that Clarity counts as a write, which a `readonly` function cannot make ([Read-only functions](types.md#read-only-functions)).

## The contracts that Clarinet provides

The compiler knows the contracts that Clarinet provides without any declaration: the boot contracts, such as `pox-5` and `bns`, and the sBTC contracts `sbtc-token`, `sbtc-registry` and `sbtc-deposit`. A source imports them by their mainnet identifier, and their functions, tokens and traits are typed like those of the project.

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
    (and (> sats u0) (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer sats tx-sender current-contract none)))
    (ok true)))
```

Their interfaces are in [src/contracts.json](../src/contracts.json). The compiler also ships the SIP-009, SIP-010 and SIP-013 traits, which a source imports the same way, with no dependency. Clarinet replaces these mainnet identifiers on testnet ([Deploying on testnet](testnet.md)). Another contract at these addresses, such as `sbtc-withdrawal`, is an ordinary dependency, which `lucidc deps add` fetches.

## Traits

`trait` declares a trait in a contract: the functions that a contract must have to implement it. A contract that implements it imports it under an alias and names it after `implements`.

```lucid file=Traits.luc
contract Traits {
    trait reader {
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

Clarinet checks that the contract has each function of the trait, with its types. `implements` also takes the path of a trait, `.traits::reader`, and several traits, `implements A, B`. The SIP traits are implemented this way: `contract ClarityCoin implements Sip010 {` in [ClarityCoin.luc](../examples/ClarityCoin.luc).

## A trait as a parameter

A parameter of type `Trait<I>` takes any contract that implements the trait `I`, and a call on it is a dynamic `contract-call?`. `contract.of(t)` gives the principal of the contract.

```lucid
import { reader as Reader } from .traits;
import service from .service;

contract Consumer {
    const ERR_UNKNOWN_SOURCE = err(403);

    public fn read_from(target: Trait<Reader>): Result<uint, uint> {
        return target.read_value(7);
    }

    public fn read_trusted(target: Trait<Reader>): Result<uint, uint> {
        require(contract.of(target) == service, ERR_UNKNOWN_SOURCE);
        return target.read_value(7);
    }
}
```

```clarity
(use-trait Reader .traits.reader)

(define-public (read-from (target <Reader>))
  (contract-call? target read-value u7))

(define-public (read-trusted (target <Reader>))
  (begin
    (asserts! (is-eq (contract-of target) .service) ERR_UNKNOWN_SOURCE)
    (contract-call? target read-value u7)))
```

The caller chooses the contract, and any contract that implements the trait will do, one written to lie included. Before trusting what it returns, or letting it move assets, check which contract it is, as `read_trusted` does. The alias stays as written in the Clarity, `<Reader>`. The parameter takes a contract, literal or imported, not a `principal`, and is not one either: where a `principal` is expected, `contract.of(target)` gives it. A call through a trait counts as a write for Clarity, so a `readonly` function cannot make one.

## Modules

A file without `contract` is a module: it holds structs, type aliases, constants and [functions](#functions-of-a-module), which the contracts of a project import. Nothing of it is deployed on its own. A struct or an alias is replaced by its type; a constant is copied into each contract that imports it, with the constants its value names. A file with a `contract` shares its structs, aliases and constants the same way.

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

A copied constant is evaluated when each contract that imports it is deployed, and frozen there: changing the module changes the contracts compiled afterwards, never one already deployed. `BASE`, copied because `ERR_ZERO_PRICE` names it, is not in scope. To read it, `Shop` imports it; to declare a `BASE` of its own, it imports this one under another name, `import { BASE as ERROR_BASE, … }`, and the copy takes that name.

A shared constant gives the type of its literals, with a `u` suffix, `err(7u)`, or an annotation, `const PRICES: Range = …`. Without either, the type of a literal would follow the uses in each file that imports it, and the same constant could be an `int` error in one contract and a `uint` in another. The import is refused instead:

<!-- lucid file types/Errors.luc
// types/Errors.luc: error codes and limits shared by the contracts of a project.
struct Range { low: uint, high: uint }

const BASE = 400u;
const ERR_ZERO_PRICE = err(BASE + 1u);
const ERR_OUT_OF_RANGE = err(BASE + 2u);
const PRICES: Range = { low: 1, high: 1_000_000 };
const LOOSE = err(7);
-->
<!-- lucid program Market.luc
import { LOOSE } from "./types/Errors.luc";
contract Market {
}
-->
```text
Market.luc:1:10: error: constant `LOOSE` of "./types/Errors.luc" (line 8) has an integer literal without a suffix, `7`: a shared constant gives the type of its literals, which would otherwise come from the uses in each file that imports it. Write `7u` for a uint, or annotate the constant with its type (`const LOOSE: … = …`)
 1 | import { LOOSE } from "./types/Errors.luc";
   |          ^^^^^
```

A constant is shared only when its value is the same wherever it is evaluated: literals, `ok`, `err`, `some`, `none`, tuples, lists, principals and operators on them. `const OWNER = tx.sender;` is not. The functions of a contract, its variables, maps, tokens and traits are never imported from a file: they belong to a deployed contract, which is imported by name and called. A module stays a source file: only contracts appear in `lucid.json`.

### Functions of a module

A module declares functions without a visibility, `fn name(…): T { … }`. A contract imports one as it imports a constant, under its name or another with `as`, and holds a private copy of it, `define-private`, with the functions and the constants that it uses, each copied once:

```lucid file=lib/Math.luc
// lib/Math.luc: arithmetic shared by the contracts of a project.

/// `a / b` rounded up. Aborts when `b` is 0.
fn div_up(a: uint, b: uint): uint {
    let q = a / b;
    return if a % b == 0 { q } else { q + 1 };
}

/// `a * b / c` rounded up. Aborts when `c` is 0, and when `a * b` exceeds the largest uint.
fn mul_div_up(a: uint, b: uint, c: uint): uint {
    return div_up(a * b, c);
}
```

```lucid file=Vault.luc
import { mul_div_up } from "./lib/Math.luc";

contract Vault {
    readonly fn shares(amount: uint, supply: uint, assets: uint): uint {
        return mul_div_up(amount, supply, assets);
    }
}
```

```clarity
(define-private (div-up (a uint) (b uint))
  (let ((q (/ a b)))
    (if (is-eq (mod a b) u0)
      q
      (+ q u1))))

(define-private (mul-div-up (a uint) (b uint) (c uint))
  (div-up (* a b) c))
```

A copy costs what the same function written in the contract costs, and a contract that imports none of the functions of a module holds no copy. `div_up`, copied because `mul_div_up` calls it, is not in the scope of `Vault`: to call it, `Vault` imports it. A function imported and never called is copied all the same, and gets the warning `unused-import`.

The examples hold such a library, [lib/Math.luc](../examples/lib/Math.luc): `min`, `max`, `div_up`, `mul_div_down` and `mul_div_up`, each documented with what it returns and when it aborts. [Vault.luc](../examples/Vault.luc) imports it to round its shares in its own favour.

### What a function of a module reads

A function of a module reads its parameters and bindings, the constants, structs, type aliases and functions of its module and of the modules that it imports, the contracts and the traits that its module imports, and the standard library, `tx.sender`, `block.height` or `stx.transfer` included; in a copy, `contract.self` is the contract that holds it. Any contract may import the function, so the state of the contract is not among its names: the contract gives it as an argument, as `Exchange` gives `bps`.

```lucid file=lib/Fees.luc
import { mul_div_up } from "./Math.luc";

/// The fee of `amount` at `bps` basis points, rounded up.
fn fee(amount: uint, bps: uint): uint {
    return mul_div_up(amount, bps, 10_000);
}
```

```lucid file=Exchange.luc
import { fee } from "./lib/Fees.luc";

contract Exchange {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100);

    state bps: uint = 30;

    public fn set_bps(value: uint): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        bps = value;
        return ok(true);
    }

    readonly fn fee_of(amount: uint): uint {
        return fee(amount, bps);
    }
}
```

```clarity
(define-private (fee (amount uint) (bps-1 uint))
  (mul-div-up amount bps-1 u10000))

(define-read-only (fee-of (amount uint))
  (fee amount (var-get bps)))
```

A parameter or a binding of the copy named like a declaration of the contract takes another name in its Clarity, its name followed by `-1`, or the first number free: the parameter `bps` of `fee` is `bps-1` in `Exchange`, which declares `bps`. The source keeps its names.

What a module cannot know is refused in its functions:

| Written in a function of a module | Refused, because |
|---|---|
| A name of the contract: a `state` variable, a map, a token, a function | The module does not know which contract imports it: the contract gives the value as an argument |
| A `clarity { }` block | The compiler cannot check that its names are those of the module, not of the contract |

### Calling a contract from a module

A module imports a deployed contract as a contract does, before its declarations, and its functions call it. The copy calls the contract written out, as the contract's own call does:

```lucid file=lib/Prices.luc
// lib/Prices.luc: values at the price of the oracle.
import oracle from .oracle;

/// The value of `quantity` units of the asset `id`.
fn value_of(id: uint, quantity: uint): uint {
    return oracle.price(id) * quantity;
}
```

```lucid file=Quotes.luc
import { value_of } from "./lib/Prices.luc";

contract Quotes {
    readonly fn quote(id: uint, quantity: uint): uint {
        return value_of(id, quantity);
    }
}
```

```clarity
(define-private (value-of (id uint) (quantity uint))
  (* (contract-call? .oracle price id) quantity))

(define-read-only (quote (id uint) (quantity uint))
  (value-of id quantity))
```

The contract must be one that the build knows, as for a contract's import: a contract of the project, a dependency, or one that [Clarinet provides](#the-contracts-that-clarinet-provides). Otherwise the import is refused at its name, in the module.

### A trait as a parameter in a module

A function of a module takes a trait that its module imports, `Trait<Sip010>`, and calls it. A contract that copies the function holds the `use-trait` of that trait once: under its own alias when it imports the same trait, under the alias of the module otherwise.

```lucid file=lib/Balances.luc
// lib/Balances.luc: balances in any SIP-010 token.
import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;

/// The balance of `who` in `token`.
fn balance_in(token: Trait<Sip010>, who: principal): Result<uint, uint> {
    return token.get_balance(who);
}
```

```lucid
import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
import { balance_in } from "./lib/Balances.luc";

contract Wallet {
    public fn held(token: Trait<Fungible>): Result<uint, uint> {
        return balance_in(token, tx.sender);
    }
}
```

```clarity
(use-trait Fungible 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)

(define-private (balance-in (token <Fungible>) (who principal))
  (contract-call? token get-balance who))

(define-public (held (token <Fungible>))
  (balance-in token tx-sender))
```

A call through a trait counts as a write for Clarity: a `readonly` function of the contract cannot call `balance_in`, and the error stands at that call. A trait that a copy brings is not in the scope of the contract, as a constant copied for a function is not: to name it in its own functions, the contract imports it.

### Checked alone, and in each copy

A module is checked on its own whenever a build reads it, and by `lucidc check lib/Math.luc`; each copy is checked again in the contract that imports it, as if written there ([Checking without writing](project.md#checking-without-writing)):

| Checked once, in the module | Checked in each copy |
|---|---|
| Its names, the contracts and the traits that it imports, each body against the types that it declares, recursion, the `@error` list of each function | A call from a `readonly` function: a function that transfers STX or calls through a trait is refused there |
| Each error once per build, at its line in the module | Its names against the contract's, the warnings, which `@allow` before `contract` silences, and Clarinet's validation |

Alone, a module knows the contracts of the build: a dependency, or a contract that Clarinet provides, with the types of its functions; a contract of the project by its name only, its calls typed in each copy. `lucidc check lib/Prices.luc` takes the dependencies with `--dep`, as for a contract checked alone.

A diagnostic of a copy stands at its line in the module, once, whatever the number of contracts that copy it.
