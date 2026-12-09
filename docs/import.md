# Importing a Clarity contract

`lucidc import` writes a Lucid project from a Clarity contract, a deployed one or a file, or converts the contract into a project that you have. The Lucid behaves as the original: what Lucid cannot write stays Clarity, in a block, and what Clarity 7 cannot say refuses the import. This page imports a contract, says what the project holds, how to check it, and how to convert the contracts of a project one by one.

## A contract in a file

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

A file says nothing of its version of Clarity, which changes how it reads: `--clarity-version` gives it.

```text
$ lucidc import counter.clar --clarity-version 2
counter: imported counter.clar, in Clarity 2, deployed as `counter`
  lucid.json
  src/Counter.luc: 5 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in blocks, 2 migrations
  IMPORT.md: where the contract comes from, and the 3 notes of the Lucid, each with its line and its reason
The interface is not compared: no interface of counter.clar is given (--interface).
In counter, `lucidc build` compiles the project and has Clarinet validate it.
```

`src/Counter.luc`:

```lucid
contract Counter {
    // A counter (Clarity 2).
    const ERR_TOO_BIG = err(100);
    state count: uint = 0;
    state started: uint = 0;

    // Run once, at deployment.
    // lucidc import: code run at deployment: Lucid has no form for it (an `init` block is a candidate for v0.18)
    clarity {
        (var-set started tenure-height)
    }

    public fn add(n: uint): Result<uint, uint> {
        require(n < 10, ERR_TOO_BIG);
        count += n;
        return ok(count);
    }

    readonly fn age(): uint {
        return block.tenure_height - started;
    }
}
```

The folder is named after the contract, or by `--out DIR`, and must not exist. The deployment name is the name of the file, or the one of `--name`. `--interface FILE.json`, the interface of the contract as the Clarinet SDK or a node gives it, gives the return types and is compared with the Lucid's ([Checking the import](#checking-the-import)); its `clarity_version` gives the version when `--clarity-version` does not.

A file that calls another contract needs its source, `--dep NAME=FILE.clar`, copied into `deps/` with the `FILE.json` beside it, if any: the interface there types the results of the calls, and a deployed contract, `'SP….feed`, needs at least its epoch and Clarity version there ([Dependencies](project.md#dependencies)). `.feed` stays a contract of the project's deployer, given as `--dep feed=feed.clar`; `'SP….feed` is given as `--dep SP….feed=feed.clar`. Each contract that the file or one of those calls must be given, or be one that the compiler knows; the import says which are missing. A contract named only as a value, a principal compared or stored, needs nothing.

## A deployed contract

```text
$ lucidc import SP….vault
vault: imported SP….vault, deployed in Clarity 2 at height 41
  lucid.json
  src/Vault.luc: 9 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in blocks, 2 migrations
  deps/SP….feed.clar: SP….feed, published at height 40, called by SP….vault
  SP….pool: not deployed, named by SP….vault: recorded in `dependencies`, not fetched
  IMPORT.md: where the contract comes from, and the 3 notes of the Lucid, each with its line and its reason
The type checker gives src/Vault.luc the interface of SP….vault.
In vault, `lucidc build` compiles the project and has Clarinet validate it.
```

The node gives the source, its version, the interface and the height. The contracts that the source names are fetched as `lucidc deps add` fetches them ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)), those it calls with their interfaces; `--api URL` names another node.

A contract of the same deployer, `.feed` in the original, is written `'SP….feed`: a project deployed from another address has no `.feed` of its own, and the id names the contract that the original called. The contract itself, `.vault`, stays `.vault`.

## The project

| File | Content |
|---|---|
| `lucid.json` | The manifest, pinned to this compiler, epoch 4.1, `"out_dir": "contracts"`, the contract under its deployment name, the dependencies with the height that published them ([The manifest](project.md#the-manifest)) |
| `src/Label.luc` | The contract in Lucid, laid out by `lucidc fmt` |
| `deps/` | The contracts that it names, each with its interface or its epoch and version beside it |
| `IMPORT.md` | When there is something to note: where the contract comes from, how to check it, each block and migration with its line in the Lucid, its line in the original and its reason, and each constant renamed |
| `.gitignore` | `build/` |

## What the Lucid keeps

- **The published names.** Functions, parameters, variables, maps and tokens keep their Clarity names, through `@name("…")` where Lucid spells the name otherwise, `@name("getBalance") readonly fn get_balance`, `@name("TOTAL") state total`; a field keeps its name, between backticks when Lucid has no spelling for it; a contract, a function or a trait of another contract is written as that contract publishes it, `'SP….zvstBTC.getBalance()` ([Naming](naming.md)).
- **The constants** take the spelling of Lucid, `err-too-big` becoming `ERR_TOO_BIG`, a name without a separator uppercased whole, `sBTC` becoming `SBTC`: no other contract reads them. One whose spelling another constant or definition takes keeps its Clarity name through `@name`, `@name("sBTC") const SBTC_2`; `IMPORT.md` lists them all. `--keep-names` keeps every Clarity name, through `@name`.
- **The bindings** keep their names, in snake_case when they have capitals, `totalAmount` becoming `total_amount`; one that would start with `u` and a digit takes a `_` after the `u`, `U33dER` becoming `u_33d_er`, since Clarity reads `u33d-er` as a number ([Naming](naming.md#names-in-snake_case)).
- **The return types** come from the interface. Without one, the type checker infers them, the calls to another contract typed by that contract's interface; a function whose result nothing types stays Clarity.
- **The comments**, as `//` before the declaration or the statement that held them.

## Clarity blocks, migrations and refusals

What Lucid has no form for is kept whole in a `clarity { }` block, under a `// lucidc import:` line that says why: code run at deployment, an `as-contract` whose response is read, or a definition that the compiler refuses, with its message. The rest of the contract calls it by name ([Names, and Clarity written as is](guide-clarity.md#names-and-clarity-written-as-is)).

A form of Clarity 1 to 3 that Clarity 7 writes otherwise is migrated, and noted:

| Clarity 1–3 | Lucid | Why it is noted |
|---|---|---|
| `block-height` | `block.tenure_height` | Since epoch 3.0, Clarity 1 and 2 read `block-height` as the tenure height |
| `(as-contract tx-sender)` | `contract.self` | Clarity 7 has no `as-contract`, and names the contract `current-contract` |
| `as-contract` | `as contract with all_assets_unsafe { … }` | Clarity 7 asks which assets the body may move: write them in place of `all_assets_unsafe`, which the warning `all-assets-unsafe` reports until you do ([Asset outflows](assets.md)) |

In a `clarity` block, they are written in Clarity 7: `tenure-height`, `current-contract`, `as-contract?`.

What has no exact form in Clarity 7 refuses the import, at its line, and nothing is written: `at-block`, which no Clarity since version 5 has; `get-block-info?` in Clarity 1 and 2, whose height is a tenure height since epoch 3.0, which no later form reads; `with-stacking`; a definition under a name that Clarity 7 reserves; a parameter or a binding named like a definition; a word that Clarity reads as a number, `u` and a digit, which only a file can hold (`u1x`), or a contract so named, `.u1-token`, which Clarity 1 named and Clarity 7 cannot.

```text
$ lucidc import SP….old
SP….old:3:1: error: the import is refused: `at-block` reads the state of a past block: Clarity 5 removed it, and no form of Clarity 7 reads the past
 3 | (define-read-only (then) (at-block (var-get checkpoint) (var-get n)))
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

## Checking the import

Before it writes, the import compiles the project as `lucidc build` does, Clarinet apart, and compares the interface that the type checker gives with the original's: the node's, or that of `--interface`, each constant of the original under the name that the import gave it. A difference refuses the import, and nothing is written; `--allow-abi-change` writes it anyway, the differences listed in `IMPORT.md` and in the output. Without an interface, nothing is compared, and the output says so.

Then, in the folder:

- `lucidc build` has Clarinet validate the project with its dependencies, and writes the Clarity to `contracts/`.
- That Clarity is not the original's: it is Clarity 7, written by lucidc. Compare their behaviour, with the tests of the original run against both, or the same calls in a simnet. `lucidc verify` compares a deployed contract with the project that built it, which an import did not.
- Read each block and each migration of `IMPORT.md` against the original.
- `lucidc deps check` compares `deps/` with the node.

## Into a project

`--into lucid.json` converts the contract into the project of that manifest, in place of the Clarity that it replaces, rather than into a new folder. In a project that calls `SP….vault`, fetched by `lucidc deps add`:

```text
$ lucidc import SP….vault --into lucid.json
lucid.json: SP….vault, deployed in Clarity 2 at height 41, converted into the project at its id
  lucid.json: `SP….vault` among the contracts, written in Lucid
  src/Vault.luc: 9 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in blocks, 2 migrations
  deps/SP….feed.json: the interface of SP….feed, which the Lucid calls
  removed: deps/SP….vault.clar, deps/SP….vault.json; the original stays on chain
  src/Vault.import.md: where the contract comes from, and the 3 notes of the Lucid, each with its line and its reason
The type checker gives src/Vault.luc the interface of SP….vault.
`lucidc build` deploys it at SP….vault in Clarinet's simnet, in place of the original: the contracts that name it are unchanged. On chain, only the owner of SP… can deploy a contract there.
```

The Lucid goes to `src/`, named after the contract, with its notes beside it, `src/Vault.import.md`, which say what `IMPORT.md` says of a new project.

The notes, `IMPORT.md` or `src/Vault.import.md`, are written only when there is something to note: a definition kept in a `clarity` block, a migration, a constant published under another name, or a difference of the interface that `--allow-abi-change` lets through. They list what to read against the original; a contract converted whole, under the same names, has none, and the output says where it comes from.

- **A deployed contract keeps its id.** Its entry moves from `dependencies` to `contracts`, named by the id, `{ "name": "SP….vault", "source": "src/Vault.luc" }`, and its files leave `deps/`: the original stays on chain. `lucidc build` deploys the Lucid at that id in Clarinet's simnet, in place of the original, which leaves the simnet: every contract that names `SP….vault`, in Lucid or in Clarity, is unchanged, and the dependencies of a project convert one by one ([Dependencies](project.md#dependencies)). On chain, only the owner of the address can deploy a contract at that id; deployed by another address, under another name, the Lucid is another contract, and the contracts that name `SP….vault` still call the original. In the Lucid, `.feed` and the contract itself are written by their ids, since Clarity reads `.feed` there as a contract of that address.
- **A file keeps its name**: the one that `lucid.json` gives it, or the name of the file, or `--name` for a file that the manifest does not list. The file and the `.json` beside it are removed when they are in the project: the Lucid replaces them. Its version and its interface are those of that `.json` unless `--clarity-version` or `--interface` gives them, and the contracts that it calls are those of the project, its Clarity dependencies and its contracts written in Lucid. The file of a deployed dependency is converted by its id.
- The contracts that the Lucid names and the project lacks are added as `lucidc deps add` adds them; one that the project has with its epoch and version only gets its interface as served, which types the calls of the Lucid.

Nothing is written when the import is refused, nor when the project does not compile, before or after; nor for a contract that Clarinet deploys itself (a boot contract, the sBTC token), one that the project has in Lucid already, or one that a dependency deployed in an earlier epoch uses, by `contract-call?` or for a trait.

```text
$ lucidc import SP….feed --into lucid.json
lucidc: error: `SP….vault` (epoch 2.1) uses `SP….feed`: convert `SP….vault` first
```

Clarinet deploys a contract after those it uses, each in the epoch that published it, and the Lucid deploys in epoch 4.1, which takes Clarity 7 only: the vault, a Clarity 2 contract, cannot move to 4.1 after the feed (`Clarity 2 can not be used with 4.1`, in `clarinet check` as in the simnet), nor stay in 2.1 before it (`unable to order requirements`). Converted first, the vault deploys in 4.1, and the feed after it.

With `--message-format json`, the report has `into`, the manifest, in place of `out`; its `files` are the paths written from the folder of the manifest, and `removed` the files removed.

## In the playground

The [playground](https://bertho-zero.github.io/lucid/playground/) converts a contract with the same import, built into the page. *Convert to Lucid*, above a Clarity file in the editor, converts it in two ways:

- *In this project*, as `--into` converts it: a deployed dependency keeps its id, and the run panel calls the Lucid there, in place of the original, so that the contracts that name it are unchanged; a file keeps its name. On chain, only the owner of the address can deploy a contract at that id: the simnet of the page deploys it there as `lucidc build` does in Clarinet's ([Into a project](#into-a-project)). *Undo* gives the project back.
- *In a new project*, *X (Lucid)*, as `lucidc import` writes one. The original is beside it as a dependency of that project in the page, so that Clarinet validates both and the run panel calls both: a deployed contract at its id; a file as `NAME-original`, in the last epoch that takes its version, as the chain runs it today (4.0 for Clarity 1 to 6, 4.1 for Clarity 7), and not when it names a dependency that the simnet deploys later, which the page says. `lucidc import` does not write it, and the download holds it. *Back to* returns to the project converted from.

The line under the bar says what was done, `Converted v0-vault-sbtc: 153 definitions, same interface.`, then what was kept in Clarity or migrated, if anything, and the notes, which are written as the command writes them, when there is something to note. The Clarity of the contract converted is shown beside it.

A dependency whose name is the id of a deployed contract is imported from its id, fetched from Hiro's API as the command fetches it. The answers that the page already has are not asked again: a contract just fetched converts with no request. Any other Clarity file is imported as a file: the form asks its version of Clarity, as `--clarity-version` gives it, the one that a `.json` beside the file gives or that its first line says (`;; A counter (Clarity 2).`) chosen already, and the name of the file is its deployment name unless `lucid.json` gives it one. *New project*, *Clarity file…*, starts from a Clarity file, `contract.clar`, to paste a contract into, with the form open on it; *Add dependency* fetches a deployed contract that the file calls. *New project*, *From a deployed contract…*, asks an id, and makes a project named after the contract once it is fetched, with the contracts that it names; *Cancel* leaves the project shown as it was. The source of a deployed contract is read-only in the editor, as `lucidc deps check` compares it with the node.

The simnet starts empty, not from the state of the contract on chain. A refusal is said under the bar and stands in *Problems* at its line of the file, and the project stays as it was.

## As JSON

`--message-format json` writes what was done as one JSON object on standard output, `{"schema":1,"type":"import",…}`: the `compiler`, the `original` (`id` or `file`, `api`, `clarity_version`, `publish_height`), the `contract` and its `label`, the folder `out`, the `files` written, the `dependencies` as `lucid.json` lists them, the counts of `definitions` (`lucid`, `clarity`, `deployment`) and `migrations`, each of the `notes` (`kind`, `line`, `lucid_line`, `definition`, `reason`), the `comments` kept, the `constants` renamed or kept through `@name` (`name`, `lucid`, `published`, and `taken`, the spelling another took), and the `interface` check (`compared`, `same`, `differences`). An error is written as the JSON diagnostics of every command, on standard error, a refusal at its line with the origin `"import"` ([Diagnostics as JSON](project.md#diagnostics-as-json)).
