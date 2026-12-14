# Importing a Clarity contract

`lucidc import` turns a Clarity contract, in a file or deployed, into a Lucid project that behaves as the original, or converts it into a project that you have, where `lucidc own` makes a copy of it yours. What Lucid cannot write stays Clarity, and what Clarity 7 cannot say refuses the import.

## Importing a file

`lucidc import FILE.clar` imports a contract from its source. A counter written in Clarity 2, `counter.clar`:

```clarity
;; A counter (Clarity 2).
(define-constant err-too-big (err u100))
(define-data-var count uint u0)
(define-data-var started uint u0)

;; Run once, at deployment.
(var-set started block-height)

(define-public (add (n uint))
  (begin
    (asserts! (< n u10) err-too-big)
    (var-set count (+ (var-get count) n))
    (ok (var-get count))))

(define-read-only (age)
  (- block-height (var-get started)))
```

A file does not say which version of Clarity it is written in, and the version changes how it reads: `--clarity-version` gives it.

```text
$ lucidc import counter.clar --clarity-version 2
counter: imported counter.clar, in Clarity 2, deployed as `counter`
  lucid.json
  src/Counter.luc: 5 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in `init`, 2 migrations
The interface is not compared: no interface of counter.clar is given (--interface).
In counter, `lucidc build` compiles the project and has Clarinet validate it.
```

`counter/src/Counter.luc`:

```lucid
// Imported from counter.clar.

contract Counter {
    // A counter (Clarity 2).
    const ERR_TOO_BIG = err(100);
    state count: uint = 0;
    state started: uint = 0;

    init {
        // Run once, at deployment.
        // lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`: since epoch 3.0 it reads the tenure height
        started = block.tenure_height;
    }

    public fn add(n: uint): Result<uint, uint> {
        require(n < 10, ERR_TOO_BIG);
        count += n;
        return ok(count);
    }

    readonly fn age(): uint {
        // lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`: since epoch 3.0 it reads the tenure height
        return block.tenure_height - started;
    }
}
```

The first line says where the contract comes from. Each `// lucidc import:` line marks what to read against the original, here `block-height` migrated twice ([Migrations](#migrations)). The code that the original ran at deployment is in `init` ([Code run at deployment](#code-run-at-deployment)). These are `//` comments, which the published Clarity does not carry.

A file takes these options:

| Option | What it gives |
|---|---|
| `--clarity-version N` | The version of Clarity of the file, 1 to 7 |
| `--interface FILE.json` | Its interface, as the Clarinet SDK or a node writes it: its version, the return types of its functions, and the interface to compare with ([Checking the import](#checking-the-import)) |
| `--dep NAME=FILE.clar` | A contract that it calls; repeat it for each one |
| `--name NAME` | Its deployment name; by default, the name of the file |
| `--out DIR` | The folder to write, which must not exist; by default, the deployment name |

`--dep` takes the name that the file uses: `--dep feed=feed.clar` for `.feed`, `--dep SP….feed=feed.clar` for `'SP….feed`. A `feed.json` beside it gives its interface, which types the results of the calls; a deployed contract needs one ([Dependencies](project.md#dependencies)). The import says which contracts are missing. A contract that the file only compares or stores, as a principal, needs none.

## Importing a deployed contract

`lucidc import ADDRESS.name` fetches the contract from a Stacks node: its source, its version, its interface and the height that published it. Hiro's API is the default node; `--api URL` names another.

```text
$ lucidc import SP….vault
vault: imported SP….vault, deployed in Clarity 2 at height 41
  lucid.json
  src/Vault.luc: 9 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in `init`, 2 migrations
  deps/SP….feed.clar: SP….feed, published at height 40, called by SP….vault
  SP….pool: not deployed, named by SP….vault: recorded in `dependencies`, not fetched
The type checker gives src/Vault.luc the interface of SP….vault.
In vault, `lucidc build` compiles the project and has Clarinet validate it.
```

The contracts that the vault names are fetched as `lucidc deps add` fetches them ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)): the feed that it calls, with its interface, and the pool, never deployed, recorded as such.

A contract of the same deployer, `.feed` in the original, is written by its id, `'SP….feed`: deployed from another address, the Lucid would find no `.feed` of its own. The contract itself, `.vault`, stays `.vault`. When a contract that it names calls it back, the original is fetched among the dependencies too: on chain, that contract calls the original, not the Lucid deployed from another address.

The address that deployed the original stays wherever its code writes it: an owner, `'SP…`, a check of `tx-sender` against it, the id of another contract of that address, `'SP….feed`. A copy deployed from another address still names that address, so each of these places is marked with a `// lucidc import:` line, and the output gives their lines. Where it stands for the owner, a constant `const OWNER = tx.sender;` names the deployer of each copy instead.

From a file or from a node, the folder holds:

| File | Content |
|---|---|
| `lucid.json` | The manifest: pinned to this compiler, epoch 4.1, `"out_dir": "contracts"`, the contract under its deployment name, and its dependencies ([The manifest](project.md#the-manifest)) |
| `src/Vault.luc` | The contract in Lucid, laid out by `lucidc fmt` |
| `deps/` | The contracts that it names, each with its interface |
| `.gitignore` | `build/` |

## What the Lucid keeps

The Lucid keeps what other contracts call, and what you need to read it against the original:

- **The published names.** Functions, parameters, variables, maps and tokens keep their Clarity names, through `@name` where Lucid spells them otherwise: `@name("getBalance") readonly fn get_balance`. A field that Lucid cannot spell is written between backticks ([Naming](naming.md)).
- **The constants** take their name in capitals, each `-` written `_`, `err-too-big` becoming `ERR_TOO_BIG`: no other contract can read a constant. A name in mixed case gets a comment that gives the original, `// maxFee in the original` above `const MAXFEE`. A constant whose new spelling is already taken keeps its own name through `@name`: `@name("sBTC") const SBTC_2`. `--keep-names` keeps every Clarity name.
- **The bindings** keep their names, in snake_case: `totalAmount` becomes `total_amount`.
- **The return types** come from the interface. Without one, the type checker infers them, typing each call to another contract by that contract's interface; a function whose result nothing types stays in a `clarity` block.
- **The comments**, as `//` before the declaration or the statement that held them.
- **The order of evaluation.** `unwrap!` computes its exit value even when the value is there, where `?? return e` computes `e` only on failure. When that exit value is more than a literal or a name, both are bound first, in their order: `let value = f(); let exit_value = err(code()); value ?? return exit_value;`.
- **An `and` that runs statements.** When its last operand alone holds statements, the `and` becomes an `if` whose test is the other operands, in order: `(and (var-get gated) (asserts! (approved) ERR_UNAUTHORIZED))` is `if gated { require(approved(), ERR_UNAUTHORIZED); }`. Where its value is read, the `if` gives `false` otherwise: `(ok (and (is-none (var-get owner)) (var-set owner (some tx-sender))))` is `return ok(if owner.is_none() { owner = some(tx.sender); true } else { false });`. Each of these `if`s compiles back to the `and`. An `and` of assignments is those assignments, in order.
- **What never runs.** `var-set` gives `true`, so `(asserts! (var-set x v) e)` never fails, and `(if (var-set x v) a b)` never runs `b`. The Lucid writes `x = v;`, then `a` for the `if`, under a `// lucidc import:` line. When what never runs is all that gives the function its return type, the function stays in a `clarity` block.

## Code run at deployment

The forms that the original runs at deployment, outside any definition, become one `init { … }` where the first of them stood, in the order of the source ([Code run at deployment](contracts.md#code-run-at-deployment)). A mint, a transfer or a call whose response the original ignores is written `let _ = …;`, which ignores it too.

`init` runs after every declaration, where Clarity runs each form at its place. So the code stays in `clarity` blocks, each at its place, when:

- a constant, a variable or a supply declared after it could see the code move into `init`: its value reads or writes the state, prints, or calls a function;
- one of its forms has no Lucid form;
- lucidc refuses the `init` written.

Here, `snapshot` is computed after the first `var-set`, and is `u1`; with the `var-set` in `init`, it would be `u0`:

```clarity
(define-data-var log uint u0)
(var-set log u1)
(define-constant snapshot (var-get log))
(define-read-only (get-snapshot) snapshot)
```

The import keeps the `var-set` at its place, and says why:

```lucid
// Imported from snapshot.clar.

contract Snapshot {
    state log: uint = 0;

    // lucidc import: code run at deployment: the value of `snapshot`, declared after it, reads the state (`var-get`); `init` runs after every declaration
    clarity {
        (var-set log u1)
    }

    const SNAPSHOT = log;

    readonly fn get_snapshot(): uint {
        return SNAPSHOT;
    }
}
```

## Clarity blocks

What Lucid cannot write is kept whole in a `clarity { }` block, under a `// lucidc import:` line that says why:

- a definition with a form that Lucid has no form for, such as a `let` inside an operation, or a token whose supply cap is an expression, which `Fungible<…>` does not hold;
- a definition that lucidc refuses, with its message;
- a function whose return type nothing gives, or only what never runs ([What the Lucid keeps](#what-the-lucid-keeps));
- code run at deployment that `init` cannot hold ([Code run at deployment](#code-run-at-deployment)).

The rest of the contract calls the definitions of a block by their names ([Names, and Clarity written as is](guide-clarity.md#names-and-clarity-written-as-is)).

## Migrations

A form of Clarity 1 to 3 that Clarity 7 writes otherwise is migrated, under a `// lucidc import:` line that says what changed:

| Clarity 1–3 | Lucid | Why |
|---|---|---|
| `block-height` | `block.tenure_height` | Since epoch 3.0, Clarity 1 and 2 read `block-height` as the tenure height |
| A method that a trait of Clarity 1 declares twice | The method once, with its last signature | Clarity 1 keeps the last declaration of a method, and Clarity 7 refuses a second |
| `(as-contract tx-sender)` | `contract.self` | Clarity 7 has no `as-contract`, and names the contract `current-contract` |
| `as-contract` | `as contract with all_assets_unsafe { … }` | Clarity 7 asks which assets the body may move: write them in place of `all_assets_unsafe`, which the warning `all-assets-unsafe` reports until you do ([Asset outflows](assets.md)) |

When the contract reads the response of the body, in a `match`, a `let` or an argument, the import writes `as contract with all_assets_unsafe { stx.transfer(…) }!`: the block gives that response, and `!` cannot fail, since nothing exceeds `all_assets_unsafe` ([The end of the body](assets.md#the-end-of-the-body)). Once you write the allowances, `!` aborts the call when the body exceeds them; `?? return err(…)` returns an error instead.

In a `clarity` block, the same forms are written in Clarity 7: `tenure-height`, `current-contract`, `as-contract?`, and the method of a trait once.

## Refusals

What Clarity 7 cannot say exactly refuses the import, at its line, and nothing is written:

```text
$ lucidc import old.clar --clarity-version 2
old.clar:3:1: error: the import is refused: `at-block` reads the state of a past block: Clarity 5 removed it, and no form of Clarity 7 reads the past
 3 | (define-read-only (then (checkpoint (buff 32))) (at-block checkpoint (var-get n)))
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

| Refused | Why |
|---|---|
| `at-block` | Clarity 5 removed it, and nothing in Clarity 7 reads the past |
| `get-block-info?` in Clarity 1 and 2 | Its height is a tenure height since epoch 3.0, which no later form maps to a block |
| `with-stacking` | Clarity 6 removed it |
| A definition, or a method of a trait of the contract, named like a primitive of Clarity 7 | Clarity 7 refuses the name, which the contract publishes. A public or read-only function that implements the method of that name of a trait of an earlier version, which left the name free, is converted; the import is refused if the contract calls it, where Clarity 7 calls the native function |
| A parameter or a binding named like a definition or a primitive | Clarity 7 refuses the name, or the original aborts the call where the binding runs |
| Two values joined whose tuples have other fields, one more than the other: the branches of an `if`, the elements of a list, `is-eq`, `append`, `concat`, an exit value, a `default-to` | The original's version admitted it; Clarity 7 refuses it |
| A `fold` whose result is used where only its function's result fits, not its initial value | The original's version admitted it; Clarity 7 refuses it |
| A call with the wrong number of arguments, `map-set`, `map-insert`, `map-get?`, `map-delete` and `var-set` given one too many included | The original's version admitted it; Clarity 7 refuses it |
| `replace-at?` on a buffer or a string given an empty element, `0x` or `""` | The original's version admitted it; Clarity 7 refuses it |
| A contract named `.u1-token` | The original's version admitted it; Clarity 7 refuses it |

## Checking the import

Before it writes anything, the import compiles the project as `lucidc build` does, Clarinet apart, and compares the interface that the type checker gives with the original's: the node's, or the one of `--interface`, each constant under the name that the import gave it. A difference refuses the import; `--allow-abi-change` writes the project anyway and lists the differences. Without an interface, nothing is compared, and the output says so.

Where it finds Clarinet 4.3.0, as `lucidc build` finds it (`--clarinet`, the `CLARINET` variable, then `clarinet` in the `PATH`), the import then has Clarinet check the project as the build does, still before writing anything. When the errors that Clarinet finds are all in the Lucid that the import wrote, they refuse the import. lucidc does not check the types of the Clarity of a `clarity` block, which keeps the lines of the original, so an error there stands at its line of the original, here what Clarity 2 admitted and Clarity 7 refuses:

```text
$ lucidc import pool.clar --clarity-version 2
pool.clar:3:6: error: the import is refused: Clarinet refuses this Clarity in Clarity 7: expression types returned by the arms of 'if' must match (got '(tuple (a uint))' and '(tuple (a uint) (b bool))')
 3 |      (get a (if c {a: u1} {a: u1, b: true}))))
   |      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
lucidc: error: Clarinet refuses the project imported, and nothing is written in pool
```

An error in the Lucid, or in a block where a migration wrote two lines of the original as one, stands at its line of the Lucid, `generated contract:` before Clarinet's message. Clarinet's lints refuse nothing, and neither does its check when it fails otherwise too: in another contract, in a dependency that does not deploy, or where the chain of its check stops a deployment ([Building](project.md#building)). The import then writes the project, and the build reports them. Without Clarinet, the import writes the project, and `lucidc build` is the first to have Clarinet check it.

Then, in the folder:

- `lucidc build` has Clarinet validate the project, and writes the Clarity to `contracts/`. Expect warnings on the code that the import kept as the original wrote it: a migrated `as-contract`, for instance, reports `all-assets-unsafe` ([Warnings](warnings.md)).
- That Clarity is Clarity 7 written by lucidc, not the original's text. Compare their behaviour: run the tests of the original against both, or the same calls in a simnet.
- `lucidc verify SP….vault` checks the interface again at any later commit: `converted` while it is the original's, `different` with each change once an edit changes it ([Verifying a deployed contract](project.md#verifying-a-deployed-contract)). It does not compare behaviour.
- Read each `// lucidc import:` comment against the line of the original that it stands for; `notes`, in the [report as JSON](#the-report-as-json), gives both lines.
- `lucidc deps check` compares `deps/` with the node.

## Converting into a project

`--into lucid.json` converts the contract into the project of that manifest, in place of the Clarity that it replaces, rather than into a new folder. In a project that calls `SP….vault`, fetched by `lucidc deps add`:

```text
$ lucidc import SP….vault --into lucid.json
lucid.json: SP….vault, deployed in Clarity 2 at height 41, converted into the project at its id
  lucid.json: `SP….vault` among the contracts, written in Lucid
  deps/Vault.luc: 9 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in `init`, 2 migrations
  deps/SP….feed.json: the interface of SP….feed, which the Lucid calls
  removed: deps/SP….vault.clar; the original stays on chain
  deps/SP….vault.json: the interface of the original, kept to compare with; no dependency
The type checker gives deps/Vault.luc the interface of SP….vault.
`lucidc build` deploys it at SP….vault in Clarinet's simnet, in place of the original: the contracts that name it are unchanged. On chain, only the owner of SP… can deploy a contract there.
```

- **A deployed contract keeps its id.** The Lucid joins the contracts under `SP….vault`, and `lucidc build` deploys it at that id in Clarinet's simnet. Its source is `deps/Vault.luc`: `deps/` holds the contracts that the project calls without owning them, in Clarity or in Lucid, and `src/` the project's own. The original leaves the simnet, and its Clarity leaves `deps/`, where its interface stays to compare with. The contracts that name `SP….vault`, in Lucid or in Clarity, are unchanged: they call the Lucid.
- **On chain, only the owner of the address can deploy a contract at that id.** Deployed from another address, the Lucid is another contract, and the contracts that name `SP….vault` still call the original. [`lucidc own`](#making-a-contract-yours) makes a copy of it yours.
- **A file keeps its name**: the one that `lucid.json` gives it, else the name of the file, or `--name`. Its Lucid is in `src/`, and the file and the `.json` beside it leave the project.
- **The contracts that the Lucid names** and the project lacks are added, as `lucidc deps add` adds them.

The project must compile before the conversion and after it; otherwise nothing is written.

A Clarity contract of the project that uses the one you convert must be converted before it:

```text
$ lucidc import SP….feed --into lucid.json
lucidc: error: `SP….vault` (epoch 2.1) uses `SP….feed`: convert `SP….vault` first
```

Convert `SP….vault`, then `SP….feed`, or both in one command.

Given several ids, `--into` converts them together, each after the Clarity contracts of an earlier epoch that use it, whatever their order on the command line:

```text
$ lucidc import SP….feed SP….vault --into lucid.json
lucid.json: SP….vault, deployed in Clarity 2 at height 41, converted into the project at its id
  …
lucid.json: SP….feed, deployed in Clarity 2 at height 40, converted into the project at its id
  …
`lucidc build` deploys each at its id in Clarinet's simnet, in place of the original: the contracts that name them are unchanged. On chain, only the owner of SP… can deploy a contract there.
```

The contracts are all converted, or none: when one is refused, the error names it and nothing is written. In a project that `lucidc import` wrote from an id, the original kept among the dependencies because one of them calls it back ([Importing a deployed contract](#importing-a-deployed-contract)) converts at its id with them: give its id among theirs.

## Making a contract yours

`lucidc own` makes a copy of a contract that the project holds at an id, deployed from your address under its name. The copy is a contract of the project, its source in `src/`: the Lucid at the id, where each `'SP….feed` of a contract that is yours becomes `.feed`. In the project's own contracts, each `'SP….vault` becomes `.vault`, in `clarity` blocks too but not in comments or strings, so they call the copy. The contracts at an id are untouched: they call the originals, as on chain. In the project above, where the vault names the feed:

```text
$ lucidc own SP….feed
lucid.json: SP….feed made yours
  lucid.json: `feed` added, a copy of `SP….feed`, its source src/Feed.luc
  src/Feed.luc: copied from deps/Feed.luc
  lucid.json: `SP….feed` stays at its id: `SP….vault` names it
`lucidc build` deploys `feed` from the address of the project's deployer, and the project's own contracts call it; on chain, the original stays as deployed.
$ lucidc own SP….vault
lucid.json: SP….vault made yours
  lucid.json: `SP….vault` renamed `vault`, its source src/Vault.luc
  src/Vault.luc: moved from deps/Vault.luc
  lucid.json: the entry of `SP….feed` removed: `feed` is its copy, and no contract left at an id names it
  src/Main.luc: `'SP….vault` written `.vault` at line 1
  src/Vault.luc: `'SP….feed` written `.feed` at line 24; `'SP….vault` written `.vault` at line 32
  removed: deps/Vault.luc, deps/Feed.luc, contracts/SP….vault.clar, contracts/SP….feed.clar
  src/Vault.luc: `SP….pool`, at line 28: a contract of the original's deployer: a copy deployed from another address still names the one deployed there
`lucidc build` deploys `vault` from the address of the project's deployer, and the project's own contracts call it; on chain, the original stays as deployed.
```

The original stays at its id while a contract left at its id, in Lucid or in Clarity, names it. When none does, the copy takes its entry, its source moves from `deps/` to `src/`, and its Clarity leaves `contracts/`: a contract made yours alone is what `lucidc import SP….vault` writes in a new project, and publishes the same Clarity. Its interface stays in `deps/SP….vault.json`, to compare with.

A contract of the project with the name and the interface of the id is its copy already: no file is added, and the project's own contracts call it. Every other original whose copy is in the project goes the same way, whichever contract the run makes yours, once no contract left at an id names it and none of the project's own contracts names it by its id: above, the run of the vault removes the original of the feed too, which only the original of the vault named. `--message-format json` lists the originals removed in `originals_removed`.

Where the copy writes the address of the original's deployer, an owner for instance ([Importing a deployed contract](#importing-a-deployed-contract)), the output gives the line, where the import writes a `// lucidc import:` line above it; it gives the contracts of that address that are not yours too.

Nothing is written when:

- the id is not a contract that the project holds in Lucid: `lucidc import SP….vault --into lucid.json` converts a Clarity dependency first;
- a dependency has the name: remove it first;
- a contract of the project has the name and another interface: rename it first;
- the project does not compile, before or after.

In the [playground](#in-the-playground), *Make it mine*, above the Lucid of a contract at its id, does the same and opens the copy. Each line of the copy that still names the original's deployer gets a note there, in the editor and in *Problems*, until that line is edited.

## In the playground

The [playground](https://bertho-zero.github.io/lucid/playground/) runs the same import in the page:

| In the playground | The command |
|---|---|
| *New project*, *From a Clarity contract…*, *Convert it to Lucid* | `lucidc import`, the original kept beside the Lucid so that the run panel calls both |
| *Convert to Lucid* above a Clarity file, *In this project* | `lucidc import … --into lucid.json` |
| *Convert to Lucid*, *In a new project* | `lucidc import` |
| *Convert all to Lucid* | `lucidc import ID… --into lucid.json`, given the ids of the deployed dependencies |

The page does not have Clarinet check a conversion before it takes it: Clarinet checks the project converted as after each build, and what it refuses stands at the line of the Lucid ([Checking the import](#checking-the-import)).

*Convert all to Lucid* removes from the project the original kept beside the Lucid, unless another contract of the project names it, as a dependency that calls it back does: that dependency calls the original at its id, where *Convert all to Lucid* converts it too, `deps/Vault.luc` beside your `src/Vault.luc`. To see the dependencies call your version instead, which cannot happen on chain, where a deployed contract never changes, point the entry of the id in `lucid.json` to your source, which both entries then share: `{ "name": "SP….vault", "source": "src/Vault.luc" }`.

The run panel sends its calls from the accounts of Clarinet's devnet, and from each address that deploys a contract of the project: a function that only the deployer of a contract at its id may call is called from that address.

The tab of the Clarity of a converted contract says *same interface* while the build gives it the interface of the original, compared as the import compares them. It is computed at each build: an edit that changes the interface removes the mark. The rest of the page is described in [The playground](getting-started.md#the-playground).

## The report as JSON

`--message-format json` writes the report as one JSON object on standard output, `{"schema":1,"type":"import",…}`:

| Key | Content |
|---|---|
| `compiler` | The version of lucidc |
| `original` | `id` or `file`, `api`, `clarity_version`, `publish_height` |
| `contract`, `label` | The deployment name, and the label of the Lucid contract |
| `out` or `into` | The folder written, or the manifest converted into |
| `files`, `removed` | The paths written, and with `--into` the files removed |
| `dependencies` | As `lucid.json` lists them |
| `definitions` | The counts: `lucid`, `clarity` (in blocks), `init` (forms run at deployment written in `init`), `deployment` (forms run at deployment kept in blocks) |
| `migrations` | Their count |
| `notes` | Each block, migration and place that names the address of the original's deployer: `kind` (`clarity`, `migration` or `address`), `line` in the original, `lucid_line`, `definition`, `reason` |
| `comments` | `kept` and `total` |
| `constants` | Each constant renamed, or kept through `@name`: `name`, `lucid`, `published`, and `taken`, the spelling another name took |
| `interface` | The check: `compared`, `same`, `differences` |

Given several ids, `--into` writes one object for them all: `into`, `files` and `removed` for the whole conversion, and `imports`, the report of each contract in the order converted, without `schema`, `type` and `compiler`.

An error is written as the JSON diagnostics of every command, on standard error, a refusal at its line with the origin `"import"`; an error that Clarinet's check finds in the Lucid has the origin `"clarinet"`, and the line that refuses the import follows it ([Diagnostics as JSON](project.md#diagnostics-as-json)).
