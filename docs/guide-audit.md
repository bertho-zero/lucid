# Auditing the produced Clarity

What an auditor reads and what the chain runs is the Clarity that `lucidc` writes, not the Lucid. This page says where that Clarity is, how to read it against its source, what to check before deploying, how to compare two builds, and how to compare a project with the contract deployed.

## Where it is

With `"out_dir"` in `lucid.json`, `lucidc build` writes each contract there as `<name>.clar`: the files to commit, review and deploy. The generation that Clarinet validated, with its `Clarinet.toml`, is in `build/<epoch>/`, the folder that `build/<epoch>/CURRENT` names ([Build outputs](project.md#build-outputs)). Lucid adds no function and no runtime: each definition of the Clarity is one of the source, in its order, after the `impl-trait` and `use-trait` lines that the header and the imports give.

## Reading it

```lucid
contract Audit {
    const NOT_FOUND = err(404);

    state fallback: uint = 0;
    map scores: Map<principal, uint>;

    private fn next_fallback(): uint {
        fallback += 1;
        return fallback;
    }

    public fn score(who: principal): Result<uint, uint> {
        let found = scores[who] ?? next_fallback();
        return ok(found);
    }

    public fn settle(r: Result<uint, uint>): Result<bool, uint> {
        if let ok(amount) = r {
            scores[contract.caller] = amount;
        } else {
            return NOT_FOUND;
        }
        return ok(true);
    }

    readonly fn total(a: uint, b: uint, c: uint): uint {
        return a + b + c;
    }

    readonly fn both(a: bool, b: bool, c: bool): bool {
        return a && b && c;
    }
}
```

```clarity
(define-private (next-fallback)
  (begin
    (var-set fallback (+ (var-get fallback) u1))
    (var-get fallback)))

(define-public (score (who principal))
  (let ((found (match (map-get? scores who) lucid-opt-0 lucid-opt-0 (next-fallback))))
    (ok found)))

(define-public (settle (r (response uint uint)))
  (begin
    (match r amount (map-set scores contract-caller amount) lucid-err-1 (asserts! false NOT_FOUND))
    (ok true)))

(define-read-only (total (a uint) (b uint) (c uint))
  (+ a b c))

(define-read-only (both (a bool) (b bool) (c bool))
  (and a b c))
```

- **Names.** A name of the source is published in kebab-case, `next_fallback` as `next-fallback`; a constant keeps its capitals; `@name("…")` publishes the name it gives ([Naming](naming.md)). The names that start with `lucid-` are the compiler's: a value that the source does not name, such as the value or the error of a `match`, numbered in the order of the contract. No other name is added.
- **Layout.** A blank line between two definitions, the body of each one on the lines below its name, one statement per line; consecutive bindings share one `let`; `a + b + c` and `a && b && c` are one `+` and one `and`, where the order of evaluation is the same; a tuple is written `{ a: x }`.
- **Forms.** `require` is `asserts!`, `x?` is `try!`, `x ?? return e` is `unwrap!`, `x ?? d` is `default-to` when `d` has no effect and a `match` otherwise, as in `score` above, so that `d` runs only for `none`; `m[k] = v` is `map-set`; a statement `if c { … }` without `else` is `(and c …)`, which runs the block only when `c` holds. [From Clarity to Lucid](guide-clarity.md) gives the other forms beside their Lucid, [Control flow](control-flow.md) the forms that a block takes, and the [specification](../SPEC.md#5-ast-and-translation) every form.

## The diagnostics and their origin

Each diagnostic is placed in the Lucid source, those of Clarinet included: an error of Clarinet in the generated contract and a lint of Clarinet stand at the Lucid that produced them. `--message-format json` gives each one with its range and the stage that produced it, its `origin` ([Diagnostics as JSON](project.md#diagnostics-as-json)):

```lucid
contract Points {
    state rate: uint = 10;

    readonly fn points(amount: uint): uint {
        return amount * rate;
    }
}
```

```json
{"schema":1,"type":"diagnostic","severity":"warning","name":"clarinet:unused_data_var","code":"clarinet:unused_data_var","url":"https://bertho-zero.github.io/lucid/docs/warnings/#lints-of-clarinet","origin":"clarinet","message":"state variable `rate` is never assigned: a `const` would do","file":"Points.luc","range":{"start":{"line":2,"column":11,"offset":28},"end":{"line":2,"column":15,"offset":32}},"suggestions":[],"related":[],"rendered":"Points.luc:2:11: warning[clarinet:unused_data_var]: state variable `rate` is never assigned: a `const` would do\n 2 |     state rate: uint = 10;\n   |           ^^^^"}
```

## Before deploying

- **The compiler is pinned.** `"lucidc": "VERSION"` in `lucid.json`: another version refuses the project, and the published Clarity is rebuilt byte for byte by the one that wrote it ([Pinning the compiler](project.md#pinning-the-compiler)).
- **The published files are those of the sources.** `lucidc build --check` fails on a file of `out_dir` that differs from the Clarity compiled now, at its first difference: run it in the continuous integration.
- **No warning is left unread.** `"deny_warnings": true` stops the build on any warning; each `@allow(…)` silences one on purpose: read why ([Warnings](warnings.md)).
- **What may leave the contract.** Each `as contract with …` lists the assets that may leave the contract's balance; `with all_assets_unsafe` lets every one leave, a warning, `all-assets-unsafe`. Each `restrict assets of … with …` lists what a call may take ([Asset outflows](assets.md)).
- **Who may call.** A check on `tx.sender` accepts any contract that the signer calls; `contract.caller` is the immediate caller ([`contract.caller` and `tx.sender`](guide-solidity.md#contractcaller-is-msgsender-txsender-is-txorigin)).
- **The dependencies are those deployed.** `lucidc deps check` compares the files of the dependencies with the contracts that a node serves ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)).
- **The network.** The sources name the mainnet ids; on testnet, Clarinet replaces some of them and needs a line for the others ([Deploying on testnet](testnet.md)).

## Comparing two builds

The files of `out_dir` are committed, so a change of the sources or of the compiler shows in `git diff` on them after `lucidc build`. `lucidc build --check` shows the first difference of each file without writing anything. `lucidc build` keeps the generation before the current one, which `build/<epoch>/PREVIOUS` names:

```bash
diff -r build/4.1/$(cat build/4.1/PREVIOUS)/contracts build/4.1/$(cat build/4.1/CURRENT)/contracts
```

To compare the Clarity of two versions of the compiler, build the project with each, pinned in turn, and compare the two folders; nothing else than the compiler decides the Clarity, Clarinet validating it without changing a byte.

## Comparing with the deployed contract

Once a contract is deployed, run `lucidc verify ADDRESS.name` in the project, at the commit that was deployed. It compiles the contract with the pinned compiler and compares it with the source that a node serves: `identical` is the same bytes, `equivalent` the same code with other comments or another layout, and `different` another program, whose first differing definition the command names ([Verifying a deployed contract](project.md#verifying-a-deployed-contract)). A contract converted by `lucidc import` from the one deployed is verified by its interface, since its bytes are lucidc's: `converted` while the interface is the original's.

Before deploying a new version, run `lucidc abi diff SP….token src/Token.luc`: it compares the interface deployed with the one that the source gives, and classes each change `breaking` when a contract or a transaction that calls the old version may fail on the new one, `compatible` otherwise ([Comparing two interfaces](project.md#comparing-two-interfaces)). It compares types, not behaviour: a function that keeps its signature and changes what it does is `same`.
