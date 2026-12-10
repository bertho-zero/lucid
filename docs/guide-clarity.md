# From Clarity to Lucid

For a Clarity developer: the Lucid of each Clarity form you write, then how to bring an existing project over, which `lucidc import` starts. The Clarity after each program is what `lucidc` produces from it, the Clarity you would have written; [the standard library](stdlib.md) gives every other primitive.

## Definitions, storage and control

```lucid
contract Registry {
    const NOT_OWNER = err(403);
    const NOT_FOUND = err(404);
    const TAKEN = err(409);

    struct Entry { owner: principal, price: uint }

    state count: uint = 0;
    map entries: Map<uint, Entry>;
    fungible credit: Token;
    nonfungible badge: Token<uint>;

    public fn register(id: uint, price: uint): Result<uint, uint> {
        let owner = contract.caller;
        require(entries.insert(id, { owner: owner, price: price }), TAKEN);
        count += 1;
        badge.mint(id, owner)?;
        credit.mint(10, owner)?;
        return ok(count);
    }

    public fn reprice(id: uint, price: uint): Result<bool, uint> {
        let entry = entries[id] ?? return NOT_FOUND;
        require(entry.owner == contract.caller, NOT_OWNER);
        entries[id] = { ...entry, price: price };
        return ok(true);
    }

    public fn remove(id: uint): Result<bool, uint> {
        if let some(entry) = entries[id] {
            require(entry.owner == contract.caller, NOT_OWNER);
            entries.delete(id);
            return ok(true);
        }
        return NOT_FOUND;
    }

    readonly fn price_of(id: uint): uint? {
        return match entries[id] {
            some(entry) => some(entry.price),
            none => none,
        };
    }

    readonly fn balance(who: principal): uint {
        return credit.balance_of(who);
    }
}
```

```clarity
(define-constant NOT_FOUND (err u404))

(define-data-var count uint u0)

(define-map entries uint { owner: principal, price: uint })

(define-fungible-token credit)

(define-non-fungible-token badge uint)

(define-public (register (id uint) (price uint))
  (let ((owner contract-caller))
    (asserts! (map-insert entries id { owner: owner, price: price }) TAKEN)
    (var-set count (+ (var-get count) u1))
    (try! (nft-mint? badge id owner))
    (try! (ft-mint? credit u10 owner))
    (ok (var-get count))))

(define-public (reprice (id uint) (price uint))
  (let ((entry (unwrap! (map-get? entries id) NOT_FOUND)))
    (asserts! (is-eq (get owner entry) contract-caller) NOT_OWNER)
    (map-set entries id (merge entry { price: price }))
    (ok true)))

(define-public (remove (id uint))
  (match (map-get? entries id)
    entry
    (begin
      (asserts! (is-eq (get owner entry) contract-caller) NOT_OWNER)
      (map-delete entries id)
      (ok true))
    NOT_FOUND))

(define-read-only (price-of (id uint))
  (match (map-get? entries id) entry (some (get price entry)) none))

(define-read-only (balance (who principal))
  (ft-get-balance credit who))
```

| Clarity | Lucid |
|---|---|
| `define-constant`, `define-data-var`, `define-map` | `const`, `state`, `map` |
| `define-fungible-token`, `define-non-fungible-token` | `fungible t: Token;`, `nonfungible t: Token<T>;` |
| `define-public`, `define-read-only`, `define-private` | `public fn`, `readonly fn`, `private fn`, with the types of their parameters and result |
| `var-get`, `var-set` | the name of the variable, `=`, `+=` |
| `map-get?`, `map-set`, `map-insert`, `map-delete` | `m[k]`, `m[k] = v`, `m.insert(k, v)`, `m.delete(k)` |
| `asserts!`, `try!`, `unwrap!` | `require(c, e)`, `x?`, `x ?? return e` |
| `default-to` | `x ?? d` |
| `match` | `if let some(v) = x`, `if let ok(v) = r`, `match x { … }` |
| `get`, `merge` | `t.field`, `{ ...t, field: v }` |
| `let`, `begin` | `let` and statements, in a block |
| `ft-mint?`, `nft-mint?`, `ft-get-balance` | `t.mint(…)`, `t.balance_of(who)`: the methods of the token |
| An expression at the top level, run at deployment | a statement of `init { … }` |

Clarity runs the expressions at the top level in the order written, each after the definitions it names. Lucid writes them in one `init { … }`, which runs after every definition, wherever it stands: a constant never reads what it writes. A response that Clarity leaves unchecked at the top level is ignored with `let _ = …;`, and `try!` and `asserts!` there stop the deployment, as `?` and `require` do in `init` ([Code run at deployment](contracts.md#code-run-at-deployment)).

A tuple type used in several places gets a name, `struct`, which the Clarity writes out where it stands. A guard that returns, `if c { return e; }`, is an `asserts!`; [Control flow](control-flow.md) shows the Clarity of the forms that a block takes, and the [specification](../SPEC.md#5-ast-and-translation) lists them all.

## Calls, assets and lists

```lucid
import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;

contract Payer {
    const OWNER = tx.sender;
    const NOT_OWNER = err(403);

    public fn pay(token: Trait<Fungible>, amount: uint, to: principal): Result<bool, uint> {
        return token.transfer(amount, tx.sender, to, none);
    }

    public fn refund(amount: uint, to: principal): Result<bool, uint> {
        require(contract.caller == OWNER, NOT_OWNER);
        return as contract with stx(amount) { stx.transfer(amount, contract.self, to)? };
    }

    private fn add(amount: uint, sum: uint): uint {
        return sum + amount;
    }

    readonly fn total(amounts: List<uint, 10>): uint {
        return amounts.filter(is_positive).fold(add, 0);
    }

    private fn is_positive(amount: uint): bool {
        return amount > 0;
    }

    readonly fn token_of(token: Trait<Fungible>): principal {
        return contract.of(token);
    }

    readonly fn context(): { height: uint, caller: principal, self: principal } {
        return { height: block.height, caller: contract.caller, self: contract.self };
    }
}
```

```clarity
(use-trait Fungible 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)

(define-public (pay (token <Fungible>) (amount uint) (to principal))
  (contract-call? token transfer amount tx-sender to none))

(define-public (refund (amount uint) (to principal))
  (begin
    (asserts! (is-eq contract-caller OWNER) NOT_OWNER)
    (as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract to)))))

(define-read-only (total (amounts (list 10 uint)))
  (fold add (filter is-positive amounts) u0))

(define-read-only (token-of (token <Fungible>))
  (contract-of token))

(define-read-only (context)
  { height: stacks-block-height, caller: contract-caller, self: current-contract })
```

A trait is imported with the contract that defines it, and `use-trait` is written for you when a type names it; `impl-trait` is `implements` in the header of the contract ([Traits](imports.md#traits)). A contract call is a method call on the contract, imported by name or written `.name`; a call on a `Trait<I>` parameter is the dynamic `contract-call?`. `as-contract?` and `restrict-assets?` are `as contract with …` and `restrict assets of … with …` ([Asset outflows](assets.md)); a body that ends with a response, which Clarity refuses there, gives it inside the result of the block, a `Result<Result<T, E>, uint>`, where the `as-contract` of Clarity 1 to 3 gave the response of its body alone: `as contract with all_assets_unsafe { … }!` reads it as that `as-contract` did, its `!` never aborting since nothing exceeds `all_assets_unsafe` ([The end of the body](assets.md#the-end-of-the-body)). `map`, `filter` and `fold` are methods of the list ([Lists](lists.md)).

## Names, and Clarity written as is

```lucid
contract Raw {
    state last_id: uint = 0;

    public fn next(): Result<uint, uint> {
        last_id += 1;
        return ok(last_id);
    }

    @name("getLastId") readonly fn get_last_id(): uint {
        return last_id;
    }

    readonly fn root(n: uint): uint {
        return clarity::sqrti(n);
    }

    clarity {
        (define-read-only (legacy-total) (+ (var-get last-id) u1))
    }
}
```

```clarity
(define-data-var last-id uint u0)

(define-read-only (getLastId)
  (var-get last-id))

(define-read-only (root (n uint))
  (sqrti n))

(define-read-only (legacy-total) (+ (var-get last-id) u1))
```

A name is written in snake_case and published in kebab-case, `last_id` as `last-id`; a constant keeps its capitals. `@name("…")` publishes another name, for a function that callers already know as `getLastId` ([Naming](naming.md)). `clarity::name(…)` calls a native function by its Clarity name, and a `clarity { … }` block is copied into the contract as it is, its definitions known to the Lucid around it.

## Bringing a project over

- **The project.** `lucid.json` lists the contracts written in Lucid and the dependencies kept in Clarity; `"out_dir": "contracts"` writes the Clarity into the `contracts/` folder of your Clarinet project, where your tests run on it as before ([Building a project](project.md)). `lucidc new` writes one to start from.
- **Import a contract.** `lucidc import contract.clar --clarity-version 2`, or `lucidc import SP….name` for a deployed one, writes the project of one contract in Lucid. What Lucid cannot write stays Clarity in a `clarity { }` block, the forms of Clarity 1 to 3 are migrated, each under a comment that says why; the interface is checked against the original's ([Importing a Clarity contract](import.md)). In the [playground](https://bertho-zero.github.io/lucid/playground/), *Convert a contract…* does the same in the page.
- **Port one contract at a time.** The contracts not yet ported stay in Clarity, as dependencies that the Lucid ones call, by their local name, `.name`.
- **Type the results of a Clarity dependency.** A Clarity source does not declare what its functions return; its interface does. The `.json` beside the `.clar`, as the Clarinet SDK or a node writes it, gives Lucid those types ([Dependencies](project.md#dependencies)).
- **Deployed contracts.** `lucidc deps add ADDRESS.name` fetches the source and the interface of a deployed contract, and the contracts it calls, into `deps/` ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)).
- **What needs no declaration.** The boot contracts, `pox-5` included, and the sBTC token, registry and deposit are known to the compiler with their types ([src/contracts.json](../src/contracts.json)); so are the traits of SIP-009, SIP-010 and SIP-013, whose sources the compiler ships ([The contracts that Clarinet provides](imports.md#the-contracts-that-clarinet-provides)).
- **Check the port.** Run your Clarinet tests on the Clarity of `contracts/`, and read it against the original: [Auditing the produced Clarity](guide-audit.md).
