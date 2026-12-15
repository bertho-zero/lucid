# Storage

A contract keeps its data in `state` variables, maps and tokens, each declared in the contract. Every read and every write is one Clarity primitive, the one you would write by hand.

## State variables

`state` declares a variable with its type and its initial value. Assigning it writes it; its name reads it.

```lucid
contract Config {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100);

    state fee: uint = 25;

    public fn set_fee(value: uint): Result<uint, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        fee = value;
        return ok(fee);
    }
}
```

```clarity
(define-data-var fee uint u25)

(define-public (set-fee (value uint))
  (begin
    (asserts! (is-eq contract-caller OWNER) ERR_OWNER_ONLY)
    (var-set fee value)
    (ok (var-get fee))))
```

Only a `state` variable and a map entry can be assigned. Parameters, `let` bindings and constants are fixed: bind a new value under another name, `let next = …;`.

## Compound assignments

`x += e` is `x = x + e`, with the same Clarity. It applies to a `state` variable of type `int` or `uint`, and so do `-=`, `*=`, `/=`, `%=` and the bitwise `&=`, `|=`, `^=`, `<<=`, `>>=` ([Bitwise operators and powers](stdlib.md#bitwise-operators-and-powers)).

<!-- lucid context: state total: uint = 0; state count: uint = 0; -->
```lucid
public fn record(amount: uint): Result<uint, uint> {
    total += amount;
    count += 1;
    return ok(total);
}
```

```clarity
(define-public (record (amount uint))
  (begin
    (var-set total (+ (var-get total) amount))
    (var-set count (+ (var-get count) u1))
    (ok (var-get total))))
```

An overflow, an underflow or a division by zero aborts the transaction, as with `x = x + e`. The literal `1` takes the type of the variable, hence `u1`.

## Maps

`map` declares a map from a key type to a value type. `m[k]` reads an entry: an optional, `none` when the key is absent. `m[k] = v;` writes it, whether the key is new or present.

```lucid
contract Bank {
    map balances: Map<principal, uint>;

    public fn deposit(amount: uint): Result<bool, uint> {
        stx.transfer(amount, tx.sender, contract.self)?;
        balances[tx.sender] = (balances[tx.sender] ?? 0) + amount;
        return ok(true);
    }

    readonly fn balance_of(who: principal): uint {
        return balances[who] ?? 0;
    }
}
```

```clarity
(define-map balances principal uint)

(define-public (deposit (amount uint))
  (begin
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set balances tx-sender (+ (default-to u0 (map-get? balances tx-sender)) amount))
    (ok true)))

(define-read-only (balance-of (who principal))
  (default-to u0 (map-get? balances who)))
```

`?? 0` is the value of an absent entry ([Reporting errors](errors.md)). `+=` does not apply to a map entry, since the entry may be absent: the compiler asks for the form above.

On a map whose values are optional, `Map<K, V?>`, `m[k] = none;` stores `none`, `(map-set m k none)`: the entry stays, and `m[k]` is `some(none)`. To remove it, write `m.delete(k)` ([below](#insert-and-delete)).

## Insert and delete

`m.insert(k, v)` writes only when the key is new, and says whether it wrote: `true`, or `false` with nothing written when the key was already there. `m.delete(k)` removes an entry and returns `true` if it existed.

```lucid
contract Registry {
    const ERR_TAKEN = err(409);
    const ERR_NOT_OWNER = err(403);

    map owners: Map<uint, principal>;

    public fn claim(id: uint): Result<bool, uint> {
        require(owners.insert(id, tx.sender), ERR_TAKEN);
        return ok(true);
    }

    public fn release(id: uint): Result<bool, uint> {
        require(owners[id] == some(tx.sender), ERR_NOT_OWNER);
        return ok(owners.delete(id));
    }
}
```

```clarity
(define-public (claim (id uint))
  (begin
    (asserts! (map-insert owners id tx-sender) ERR_TAKEN)
    (ok true)))

(define-public (release (id uint))
  (begin
    (asserts! (is-eq (map-get? owners id) (some tx-sender)) ERR_NOT_OWNER)
    (ok (map-delete owners id))))
```

An `insert` written as a statement drops its result, and with it the only sign that nothing was written. The compiler warns, and gives the spelling for each intent:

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

`m.set(k, v)` is the write of `m[k] = v;` as an expression that always returns `true`.

## Completing a tuple: the spread

A stored record is rewritten whole. To change one field, read the record, then write it back with a spread: `{ ...base, f: x }` is the tuple `base` with its field `f` replaced, or added.

```lucid
contract Dao {
    const ERR_UNKNOWN = err(404);
    const ERR_DONE = err(409);

    struct Proposal { executed: bool, votes: uint }

    map proposals: Map<uint, Proposal>;

    public fn execute(id: uint): Result<bool, uint> {
        let proposal = proposals[id] ?? return ERR_UNKNOWN;
        require(!proposal.executed, ERR_DONE);
        proposals[id] = { ...proposal, executed: true };
        return ok(true);
    }
}
```

```clarity
(define-public (execute (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (asserts! (not (get executed proposal)) ERR_DONE)
    (map-set proposals id (merge proposal { executed: true }))
    (ok true)))
```

There is no `proposals[id].executed = true`: the entry may be absent, and `?? return` says what happens then.

The spread can also come last: `{ topic: "deposit", ...record }` is `(merge { topic: "deposit" } record)`, which is how an event names its topic before the record it prints. Either way the later part wins, as in `merge`: `{ ...config, paused: true }` sets `paused`, and `{ paused: true, ...config }` keeps the one of `config`.

The parts are evaluated in the order written. In `config = { ...config, fee: bump() };`, `config` is read before the call, so a write that `bump` makes to `config` is lost. Call it first: `let fee = bump();`, then `config = { ...config, fee: fee };`.

A field that the base does not have is added. Stored into a map, a misspelled field would be a new one, so the compiler refuses it and names the close field:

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

## Tokens

`token` declares a token, and its type says its kind: `Fungible`, with an optional supply cap between the chevrons, or `NonFungible<T>`, an NFT whose identifiers are of type `T`. The operations of a token are its methods.

```lucid
contract Gold {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100);
    const ERR_NOT_SENDER = err(101);

    token gold: Fungible<1_000_000>;
    token badge: NonFungible<uint>;

    public fn mint(amount: uint, to: principal): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        return gold.mint(amount, to);
    }

    public fn transfer(amount: uint, sender: principal, recipient: principal): Result<bool, uint> {
        require(tx.sender == sender, ERR_NOT_SENDER);
        return gold.transfer(amount, sender, recipient);
    }

    public fn award(id: uint, to: principal): Result<bool, uint> {
        require(contract.caller == OWNER, ERR_OWNER_ONLY);
        return badge.mint(id, to);
    }
}
```

```clarity
(define-fungible-token gold u1000000)

(define-non-fungible-token badge uint)

(define-public (transfer (amount uint) (sender principal) (recipient principal))
  (begin
    (asserts! (is-eq tx-sender sender) ERR_NOT_SENDER)
    (ft-transfer? gold amount sender recipient)))
```

The cap is not an initial supply: the supply starts at 0, `gold.mint` creates units up to the cap, and a mint beyond it aborts the transaction instead of returning an error. `Fungible` alone has no cap. The cap is a number or a constant of the contract; a cap that is computed is declared as a constant, which the token names:

<!-- lucid context: public fn mint(amount: uint): Result<bool, uint> { return gold.mint(amount, tx.sender); } -->
```lucid
const DECIMALS = 1_000_000;
const MAX_SUPPLY = 21_000_000 * DECIMALS;

token gold: Fungible<MAX_SUPPLY>;
```

```clarity
(define-constant MAX_SUPPLY (* u21000000 DECIMALS))

(define-fungible-token gold MAX_SUPPLY)
```

| Method | Clarity | Result |
|---|---|---|
| `gold.mint(amount, to)` | `(ft-mint? gold amount to)` | `Result<bool, uint>` |
| `gold.transfer(amount, sender, recipient)` | `(ft-transfer? gold amount sender recipient)` | `Result<bool, uint>` |
| `gold.burn(amount, owner)` | `(ft-burn? gold amount owner)` | `Result<bool, uint>` |
| `gold.balance_of(who)` | `(ft-get-balance gold who)` | `uint` |
| `gold.total_supply()` | `(ft-get-supply gold)` | `uint` |
| `badge.mint(id, to)` | `(nft-mint? badge id to)` | `Result<bool, uint>` |
| `badge.transfer(id, sender, recipient)` | `(nft-transfer? badge id sender recipient)` | `Result<bool, uint>` |
| `badge.burn(id, owner)` | `(nft-burn? badge id owner)` | `Result<bool, uint>` |
| `badge.owner_of(id)` | `(nft-get-owner? badge id)` | `principal?` |

`transfer` and `burn` move the tokens of the principal they name, whoever calls: Clarity checks nothing there, unlike `stx.transfer`, which moves only the STX of `tx.sender`. The contract checks that the caller may, as `transfer` does above with `require(tx.sender == sender, …)`. What a call may move out of the contract's own balance is the subject of [Asset outflows](assets.md).
