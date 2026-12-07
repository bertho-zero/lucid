# Storage: assigning a map entry, completing a tuple, capping a token

Step 11b of v0.11. A map entry is assigned like a variable, a numeric variable is updated with `+=`, a tuple is completed with a spread, and the supply cap of a token carries its name. Each form lowers to the Clarity primitive one would write by hand: the corpus ports changed their spelling without changing a single byte.

```lucid
contract Ledger {
    const ERR_UNKNOWN = err(404);
    const ERR_DONE = err(409);

    struct Proposal { executed: bool, votes: uint }

    map balances: Map<principal, uint>;
    map proposals: Map<uint, Proposal>;
    state total: uint = 0;
    fungible gold: Token(max_supply: 1_000_000);

    public fn credit(who: principal, amount: uint): Result<uint, uint> {
        balances[who] = (balances[who] ?? 0) + amount;
        total += amount;
        return ok(total);
    }

    public fn execute(id: uint): Result<bool, uint> {
        let proposal = proposals[id] ?? return ERR_UNKNOWN;
        require(!proposal.executed, ERR_DONE);
        proposals[id] = { ...proposal, executed: true };
        return ok(true);
    }
}
```

```clarity
(define-fungible-token gold u1000000)

(define-public (credit (who principal) (amount uint))
  (begin
    (map-set balances who (+ (default-to u0 (map-get? balances who)) amount))
    (var-set total (+ (var-get total) amount))
    (ok (var-get total))))

(define-public (execute (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (asserts! (not (get executed proposal)) ERR_DONE)
    (map-set proposals id (merge proposal { executed: true }))
    (ok true)))
```

| Lucid form | Generated Clarity form | Effect |
|---|---|---|
| `m[k] = v;` | `(map-set m k v)` | Writes the entry, whether the key is new or present; `k` is evaluated before `v`. Statement only. |
| `x = e;` | `(var-set x e)` | Unchanged. |
| `x += e;`, `x -= e;`, `x *= e;`, `x /= e;`, `x %= e;`; since v0.14 `x &= e;`, `x \|= e;`, `x ^= e;`, `x <<= e;`, `x >>= e;` | `(var-set x (+ (var-get x) e))`, with `-`, `*`, `/`, `mod`, `bit-and`, `bit-or`, `xor`, `bit-shift-left`, `bit-shift-right` | Exactly `x = x + e`: same Clarity, same VM abort on overflow. A `state` variable of type `int` or `uint`; the amount of a shift is a `uint`. |
| `{ ...base, f: x, g: y }` | `(merge base { f: x, g: y })` | The value of `base`, a tuple, with the named fields replaced or added; `base` is evaluated first, then the fields in order. |
| `m.set(k, v)` | `(map-set m k v)` | Expression that always returns `true`. Still accepted, like `xs.element_at(i)` next to `xs[i]`. |
| `m.insert(k, v)` | `(map-insert m k v)` | `true` and a write if the key is new; `false` and **no write** otherwise. As a statement: warning `unchecked-insert`. |
| `m.delete(k)` | `(map-delete m k)` | `true` if the entry existed, `false` otherwise. |
| `fungible gold: Token(max_supply: 1_000_000);` | `(define-fungible-token gold u1000000)` | Supply cap: the supply starts at 0, a mint beyond the cap aborts the transaction. |
| `fungible gold: Token;` | `(define-fungible-token gold)` | No supply cap. |

Migrating from v0.10: see [Migration notes](migration.md#storage).

## Assigning a map entry

`m[k] = v;` is written for a map declared by the contract, in Lucid or in a `clarity` block, like the read `m[k]`: the name is what makes it a map (see [Brackets: map or sequence](lists.md#brackets-map-or-sequence)). The key must be accepted by `K`, the value by `V`, and their literals without a suffix take the declared type: `balances[who] = 0;` stores `u0`. `m[k]` reads a `V?` and is written with a `V`. On a `Map<K, V?>`, `notes[id] = none;` stores `none`: the entry exists, `notes[id]` is `some(none)`, and nothing is deleted; to delete the entry, write `notes.delete(id)`.

`map-set` always returns `true`, whether the key is new or already present: its result tells nothing. The examples and the corpus therefore write `m[k] = v;` wherever they wrote `m.set(k, v);` without reading the result (15 sites, same Clarity); ExecutorDao keeps its two `extensions.set(…)` whose result it returns, `ok(extensions.set(…))` and `return extensions.set(…)`, like the original.

An assignment in a `readonly` function is refused by the compiler, on the statement, instead of the Clarinet message (`expecting read-only statements, detected a writing operation`); since v0.12, so are `m.set`, `m.insert`, `m.delete` and a call of a function that writes (see [Read-only functions](types.md#read-only-functions-what-clarity-counts-as-a-write)):

<!-- lucid program Vault.luc
contract Vault {
    map seen: Map<principal, bool>;
    readonly fn seen_before(who: principal): bool {
        return seen[who] ?? false;
    }
    readonly fn mark(who: principal): bool {
        seen[who] = true;
        return true;
    }
}
-->
```text
Vault.luc:7:9: error: `seen[who] = …` writes to a map, but `mark` is declared readonly: a readonly function writes nothing. Declare it `public` or `private`
 7 |         seen[who] = true;
   |         ^^^^^^^^^^^^^^^^
```

## What cannot be assigned

Only a `state` variable (`x = v;`, `x += v;`) or a map entry (`m[k] = v;`) receives an assignment. Any other target is refused, with the rewrite in the names of the source. These messages replace the former "assignment requires a storage name" and "must be a state variable":

| Target | Message |
|---|---|
| Parameter or binding | `` `amount = …`: `amount` is a parameter, immutable: Clarity has no mutable local variable. Bind the new value under another name, `let other_name = …;`. Only a state variable (`x = v;`, `x += v;`) or a map entry (`m[k] = v;`) receives an assignment `` |
| Constant | `` `LIMIT = …`: `LIMIT` is a constant, fixed at deployment. For a value that changes, declare a state variable: `state name: T = …;` `` |
| Element of a `state` list | `` `journal[i] = …`: a list is a value and is not modified in place: write `journal = journal.replace_at(i, value) ?? return ERR;`, which returns none if the index is out of bounds `` |
| Field of a `state` variable | `` `config.fee = …`: Clarity always rewrites the whole value of a state variable: write `config = { ...config, fee: fee };` ``; a nested field gives a nested spread: `config = { ...config, limits: { ...config.limits, high: high } };` |
| Field of a map entry | `` `proposals[id].executed = …`: the entry may be absent and Clarity rewrites it whole: write `let entry = proposals[id] ?? return ERR; proposals[id] = { ...entry, executed: true };` `` |
| Whole map | `` `balances = …`: `balances` is a map; an entry is written `balances[key] = value;` `` |
| `_` | `` `_` receives no assignment: to ignore a value, write `let _ = …;` `` |
| Other expression | `` `g() = …`: this expression receives no assignment. Only a state variable (`x = v;`, `x += v;`) or a map entry (`m[k] = v;`) receives an assignment `` |

The field of a variable or of an entry has no shortcut, on purpose. `config.fee = x` would hide a read and a rewrite of the whole value: with a value that has effects, the write made during the computation would be lost (see "Evaluation order" in [Completing a tuple: the spread](#completing-a-tuple-the-spread)). `proposals[id].executed = true` would have to choose, for an absent key, between a VM abort, a silently lost write and an exit from the function: `?? return` states it in the source.

## Compound assignments

`x += e`, `x -= e`, `x *= e`, `x /= e` and `x %= e`, and since v0.14 `x &= e`, `x |= e`, `x ^= e`, `x <<= e` and `x >>= e` ([Bitwise operators and powers](stdlib.md#bitwise-operators-and-powers)), are written on a `state` variable of type `int` or `uint` (including one declared in a `clarity` block), and mean `x = x op e`, `%` giving `mod`: same Clarity, same VM abort on overflow or division by zero. A literal without a suffix takes the type of the variable: `total += 1;` gives `(var-set total (+ (var-get total) u1))`. The seven `x = x ± e` of the examples and the corpus (StxDefi 3, DaoMultisig 1, Fallback 3) are written this way, without changing their Clarity; `x = x + e` remains valid.

They are refused elsewhere: on a binding or a constant (messages above), on a variable that is not numeric (`` `paused += …`: `+=` applies to a numeric state variable (int or uint), but `paused` is declared bool ``), and on a map entry, which may be absent:

<!-- lucid program Bank.luc
contract Bank {
    map balances: Map<principal, uint>;
    public fn deposit(who: principal, amount: uint): Result<bool, uint> {
        require(amount > 0, err(1));
        // Credit the account.
        stx.transfer(amount, tx.sender, contract.self)?;
        balances[who] += amount;
        return ok(true);
    }
}
-->
```text
Bank.luc:7:9: error: `balances[who]` is of type uint? (the key may be absent): write `balances[who] = (balances[who] ?? 0) + amount;`
 7 |         balances[who] += amount;
   |         ^^^^^^^^^^^^^
```

## Completing a tuple: the spread

`{ ...base, f: x }` is the value of `base`, a tuple, with field `f` replaced by `x`, or added. It is `(merge base { f: x })`, which used to be written `clarity::merge(base, { f: x })`. The three `clarity::merge` of the corpus became spreads (DaoMultisig 2, Megapont 1), with the same Clarity, and the corpus no longer has any `clarity::` form. `clarity::merge` remains available, like any function with evaluated arguments, to join two whole tuples.

- **A single spread, first or last.** Since v0.14 the spread may come after the fields: `{ topic: "deposit", ...result }` is `(merge { topic: "deposit" } result)`, the fields written, which those of `result` replace or complete; this is how an event names its topic before the record it prints, as hand-written Clarity does. Either way the later part wins, as in `merge`: `{ ...config, paused: true }` sets `paused`, `{ paused: true, ...config }` keeps the `paused` of `config`. A spread between fields is refused with the nested form that says the same in the order written (`` a spread is written first or last in a tuple, not between fields. Read in order, each part replacing the fields before it, this tuple is `{ ...{ paused: true, ...config }, fee: 2 }` ``), and so is a second spread (`` a single spread per tuple, first or last: … To join two whole tuples: `clarity::merge(config, other)` ``) and `{ ...config }` alone (`` `{ ...config }` changes nothing: write `config` ``).
- **The base is a tuple.** An optional base is refused with a hint: `` the base of a spread is optional: `proposals[id]` is of type { executed: bool, votes: uint }?. Handle the absence first: `let entry = proposals[id] ?? return ERR;` then `{ ...entry, … }` ``.
- **The type of the result** is the one Clarity gives to `merge`: the fields of the base, with the named ones replaced or added. A replaced field may change type. Written last, the base keeps its fields and their types, and a field written that it also has is replaced. The type checker infers it, and the concordance oracle compares it with the interface reported by Clarinet.
- **A literal takes the type of the field it replaces**: `{ ...entry, amount: 0 }` keeps `amount` a `uint`. With `clarity::merge(entry, { amount: 0 })`, the field becomes an `int`, and the tuple is no longer accepted by the map `entry` comes from.
- **A new field is allowed**, as with `merge`: `print({ ...listing, a: "list-in-ustx", id: id })` (Megapont). Stored into typed storage, a misspelled field would be a new field: the type checker refuses it, on the field, and names the close field:

<!-- lucid program Dao.luc
contract Dao {
    struct Proposal { executed: bool, votes: uint }
    const ERR_UNKNOWN = err(404);
    map proposals: Map<uint, Proposal>;

    public fn execute(id: uint): Result<bool, uint> {
        let proposal = proposals[id] ?? return ERR_UNKNOWN;
        // Mark it executed.
        proposals[id] = { ...proposal, executd: true };
        return ok(true);
    }
}
-->
```text
Dao.luc:9:40: error: `executd` is not a field of the values of map `proposals` (did you mean `executed`?); a spread keeps the fields of its base and adds the ones it names
 9 |         proposals[id] = { ...proposal, executd: true };
   |                                        ^^^^^^^
```

**Evaluation order.** The parts are evaluated in the order written. With the spread first, the base is evaluated before the fields: in `config = { ...config, paused: true, fee: bump() };`, `config` is read before the call, and if `bump` writes `config`, its write is lost, as in `(var-set config (merge (var-get config) { paused: true, fee: (bump) }))`. To keep it, compute first: `let fee = bump(); config = { ...config, paused: true, fee: fee };`. With the spread last, the fields come first: `{ round: bump(), paused: true, ...config }` reads `config` after the call, its write included, `(merge { round: (bump), paused: true } (var-get config))`. The suite `tests/storage.mjs` runs both cases next to the same program written by hand.

## insert: warning `unchecked-insert`

`m.insert(k, v)` writes nothing if the key already exists, and then returns `false`. Left as a statement, its result is lost, and so is the write, with nothing to say so. The warning `unchecked-insert` reports it and gives the three spellings, depending on the intent:

<!-- lucid program Vault.luc
contract Vault {
    map owners: Map<uint, principal>;
    readonly fn owner(id: uint): principal? {
        return owners[id];
    }
    public fn claim(id: uint): Result<bool, uint> {
        require(id > 0, err(1));
        // Claim the identifier.
        owners.insert(id, tx.sender);
        return ok(true);
    }
}
-->
```text
Vault.luc:9:9: warning[unchecked-insert]: `owners.insert(id, tx.sender)` writes nothing if the key already exists, and its result (false in that case) is ignored. To write in every case: `owners[id] = tx.sender;`; to require a new key: `require(owners.insert(id, tx.sender), ERR)`; to ignore it on purpose: `let _ = owners.insert(id, tx.sender);`
 9 |         owners.insert(id, tx.sender);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

`m.delete(k);` as a statement is not reported: the entry is absent after the call, whatever its result. Neither is `m.set(k, v);`: it always writes.

## Supply cap of a token

`fungible gold: Token(max_supply: 1_000_000);` gives `(define-fungible-token gold u1000000)`. The supply cap is a `uint`: a literal, a constant (`Token(max_supply: CAP)` gives `(define-fungible-token gold CAP)`) or another expression, type-checked with the message introduced in v0.9 (`` supply cap of token `gold`: expected uint, found int ``). **It is not an initial supply**: the supply starts at 0, `gold.mint(n, to)` creates units up to the cap, and a mint beyond it aborts the transaction (`SupplyOverflow`) instead of returning an error. The v0.10 spelling `Token = cap` suggested an initial supply: it is refused.

| Written | Message |
|---|---|
| `fungible gold: Token = 1_000_000;` | `` the supply cap is not an initial supply: the supply starts at 0 and a mint beyond it aborts the transaction; write `Token(max_supply: 1_000_000)` `` |
| `Token(1_000_000)` | `` name the supply cap: `Token(max_supply: 1_000_000)` `` |
| `Token(supply: 5)` | `` unknown parameter `supply`: only max_supply exists, the supply cap of the token: `Token(max_supply: 5)` `` |
| `fungible gold: Token<uint>;` | `` a fungible token has no identifier type; `Token<…>` is used with `nonfungible` `` |
| `nonfungible art: Token;` | `` `nonfungible` requires the type of its identifiers: `Token<uint>` `` |
| `nonfungible art: Token<uint>(max_supply: 5);` | `` a non-fungible token has no supply cap: `max_supply` is written with `fungible` `` |

## Indexing through an absent entry

`history[who][0]`, on a `Map<principal, List<uint, 10>>`, remains refused: `history[who]` is a `List<uint, 10>?`. The message gives the rewrite, in the names of the source: `` the value is optional: handle the absence first, for example `(history[who] ?? [])[0]`, or with `?? return e`, `!` or `match` ``. The default is `0x` for a buffer, `""` for a string.
