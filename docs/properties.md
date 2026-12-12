# Properties and invariants

A test file states what a contract guarantees, as properties and invariants written in Lucid; `lucidc test` has Rendezvous try them on generated arguments and random calls.

## A test file

A test file extends one contract, whose name follows `test`, and reads every name of it: its functions, private ones included, its constants, its `state` variables and its maps. This vault keeps a balance per account:

```lucid file=src/Vault.luc
contract Vault {
    const ERR_ZERO = err(1);
    const ERR_LOW = err(2);

    state total: uint = 0;
    map balances: Map<principal, uint>;

    readonly fn balance_of(who: principal): uint {
        return balances[who] ?? 0;
    }

    public fn deposit(amount: uint): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        balances[tx.sender] = amount;
        total += amount;
        return ok(true);
    }

    public fn withdraw(amount: uint): Result<bool, uint> {
        let balance = balance_of(tx.sender);
        require(amount <= balance, ERR_LOW);
        balances[tx.sender] = balance - amount;
        total -= amount;
        return ok(true);
    }
}
```

`"tests"` attaches its test files to the contract in `lucid.json`:

```json
{ "name": "vault", "source": "src/Vault.luc", "tests": ["src/Vault.test.luc"] }
```

The published Clarity never holds them. `lucidc build` writes their forms after the contract in its copy under `build/`, each marked `;; #[env(simnet)]`: Clarinet checks them with the contract and deploys them in the simnet only ([Build outputs](project.md#build-outputs)).

A test file declares properties, invariants, private functions and constants. It takes no imports, and calls another contract by its literal, `.token.get_balance(who)`.

## Properties

`property name(params) { … }` must hold in every case. Rendezvous calls it with arguments generated from the types of its parameters, as a random account of the simnet, its `tx.sender`. `assume(c);` discards a case where `c` is false, and `assert(c);` fails the case when `c` is false. A case passes when the block ends.

```lucid file=src/Vault.test.luc
test Vault {
    /// A deposit adds its amount to the balance of its sender.
    property a_deposit_adds_to_the_balance(amount: uint) {
        assume(amount > 0 && amount < 1_000_000);
        let before = balance_of(tx.sender);
        deposit(amount)?;
        assert(balance_of(tx.sender) == before + amount);
    }
}
```

```clarity
(define-private (test-a-deposit-adds-to-the-balance (amount uint))
  (begin
    (asserts! (and (> amount u0) (< amount u1000000)) (ok false))
    (let ((before (balance-of tx-sender)))
      (let ((lucid-x-t0 (deposit amount)))
        (asserts! (is-ok lucid-x-t0) (err (concat "src/Vault.test.luc:6:9: deposit(amount)? gave (err u" (concat (int-to-ascii (unwrap-err-panic lucid-x-t0)) ")"))))
        (unwrap-panic lucid-x-t0))
      (asserts! (is-eq (balance-of tx-sender) (+ before amount)) (err "src/Vault.test.luc:7:9: assert(balance_of(tx.sender) == before + amount)"))
      (ok true))))
```

A failure returns its place and its text, which `lucidc test` reports at that line. `x?` fails the case at its line when `x` is `none` or an `err`, the error written in the failure when it is an integer. A property has no result of its own: `require`, `return` and `?? return` are refused in it.

The cases run one after the other on the same simnet: a case starts from what the earlier ones wrote, those discarded included.

## Invariants

`invariant name { condition }` is a `bool` that must hold whatever is called. Rendezvous calls the public functions of the contract at random, with generated arguments and random accounts, and checks an invariant between two calls. An invariant reads the state and writes nothing. `called(f)` is the number of calls of the public function `f` that succeeded so far.

```lucid file=src/Invariants.test.luc
test Vault {
    /// The vault holds at least the balance of any account.
    invariant the_total_covers_each_balance {
        balance_of(tx.sender) <= total
    }

    /// Nothing is held before a deposit succeeds.
    invariant nothing_before_a_deposit {
        called(deposit) > 0 || total == 0
    }
}
```

```clarity
(define-read-only (invariant-the-total-covers-each-balance)
  (<= (balance-of tx-sender) (var-get total)))

(define-read-only (invariant-nothing-before-a-deposit)
  (or (> (default-to u0 (get called (map-get? context "deposit"))) u0) (is-eq (var-get total) u0)))

(define-map context (string-ascii 128) { called: uint })
```

A contract with an invariant gets the map `context`, where Rendezvous counts the calls that succeed, and the private function `update-context`, which it calls after each of them.

## Running them

`lucidc test` compiles and checks the project as `lucidc check` does, then runs Rendezvous on a copy of the build: the properties of each contract that has some, then its invariants. Rendezvous 1.2.0 runs on Node.js; install it beside `lucid.json`, with the Clarinet SDK of Clarinet 4.3.0:

```bash
npm install --save-dev --save-exact @stacks/rendezvous@1.2.0 @stacks/clarinet-sdk@4.3.0
lucidc test
```

`lucidc test` finds `node_modules/.bin/rv` there, or the `rv` that `--rv PATH` or the variable `RV` names. A failure stands at its line, with the case that fails, reduced to a small one:

```text
/home/me/vault/src/Vault.test.luc:7:9: error: the property `a_deposit_adds_to_the_balance` fails with amount = u1, called by wallet_4: assert(balance_of(tx.sender) == before + amount); `lucidc test --seed 1` replays it
 7 |         assert(balance_of(tx.sender) == before + amount);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

The second deposit of an account replaces its balance instead of adding to it: `deposit` should write `balances[tx.sender] = balance_of(tx.sender) + amount;`.

| Option | What it does |
|---|---|
| `--runs N` | `N` cases, or `N` runs of the invariants (100 by default) |
| `--seed N` | the seed of the cases: the same seed replays the same run |
| `--bail` | stops at the first failure, without reducing it |
| `--regr` | replays the failures kept in `.rendezvous-regressions/`, beside `lucid.json` |

A property or an invariant that is never checked fails: a property whose every case `assume` discards, or one that no case draws. The arguments cover the whole range of their type, so a narrow `assume` discards nearly every case: bound a value, `amount < 1_000_000`, rather than pin it.

## A project with dependencies

Rendezvous deploys the project with the Clarinet SDK's own plan, as Vitest does: the deployers of the dependencies hold no STX there, and Clarinet orders them ([A project with dependencies](guide-testing.md#a-project-with-dependencies)). A project that does not deploy so is refused, with the dependency that stops.

## Names that Rendezvous reads

Rendezvous runs a private function named `test-…` as a property and a read-only `invariant-…` as an invariant, filters the cases of a property with a read-only `can-test-…`, and keeps its counts in `context` and `update-context`. A contract with a test file cannot declare these Clarity names, and neither can its test files.
