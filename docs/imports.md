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

## Modules: sharing structs and constants

A file shares its structs, type aliases and constants with the files that import them. A file without `contract` holds only these and [functions](#functions-of-a-module): it is a module. Structs and aliases are replaced by their type; each constant is copied into each contract that imports it, with the constants its value names.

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

A module declares functions without a visibility, `fn name(…): T { … }`. A contract imports one as it imports a constant, under its name or another with `as`, and holds a private copy of it, with the functions and the constants that it uses, each copied once:

```lucid file=lib/Math.luc
// lib/Math.luc: arithmetic shared by the contracts of a project.

/// `a / b`, rounded up.
fn div_up(a: uint, b: uint): uint {
    if a == 0u {
        return 0u;
    }
    return (a - 1u) / b + 1u;
}

/// `a * b / c`, rounded up.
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
  (begin
    (asserts! (not (is-eq a u0)) u0)
    (+ (/ (- a u1) b) u1)))

(define-private (mul-div-up (a uint) (b uint) (c uint))
  (div-up (* a b) c))
```

A function of a module reads only its parameters and bindings, the constants, structs, type aliases and functions of its module and of the modules that it imports, and the standard library: a name of the contract that imports it is unknown there, and the contract gives it as an argument. A `clarity` block, a call of a contract and a `Trait<…>` are refused in it, as a module imports no contract.

A module is checked on its own whenever a build reads it, and by `lucidc check lib/Math.luc`: its functions against the types they declare, recursion refused, each error once at its line in the module ([Checking without writing](project.md#checking-without-writing)). Each copy is checked in the contract as if written there: a function that transfers STX is refused from a `readonly` function, and the warnings apply; a diagnostic of the copy stands at its line in the module. `div_up`, copied because `mul_div_up` calls it, is not in the scope of `Vault`: to call it, `Vault` imports it. A parameter or a binding of the copy named like a declaration of the contract takes another Clarity name in the copy, its name followed by `-1`, or the first number free: with `state amount`, a parameter `amount` is `amount-1` there.
