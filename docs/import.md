# Importing a Clarity contract

`lucidc import` writes a Lucid project from a Clarity contract, a deployed one or a file, or converts the contract into a project that you have. The Lucid behaves as the original: what Lucid cannot write stays Clarity, in a block, and what Clarity 7 cannot say refuses the import. What the import did is said in the Lucid itself, at its line. This page imports a contract, says what the project holds, how to check it, and how to convert the contracts of a project one by one. On the contracts of mainnet, 78 % of the families import with no `clarity` block, and none fails for a fault of the import ([The mainnet, imported](mainnet.md)).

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
The interface is not compared: no interface of counter.clar is given (--interface).
In counter, `lucidc build` compiles the project and has Clarinet validate it.
```

`src/Counter.luc`:

```lucid
// Imported from counter.clar.

contract Counter {
    // A counter (Clarity 2).
    const ERR_TOO_BIG = err(100);
    state count: uint = 0;
    state started: uint = 0;

    // Run once, at deployment.
    // lucidc import: code run at deployment: Lucid has no form for it (an `init` block is a candidate for v0.18)
    // lucidc import: `block-height` (Clarity 1–2) written `tenure-height`: since epoch 3.0 it reads the tenure height
    clarity {
        (var-set started tenure-height)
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

The first line says where the contract comes from: the file, or the id of a deployed contract, `// Imported from SP….vault.`, which no edit makes false. Then each thing to read against the original is a comment at its line: a definition kept in a `clarity` block and its reason, a form of Clarity 1 to 3 migrated and what changed, and a constant renamed beyond each `-` written `_`, `// sBTC in the original` above `const SBTC`. A constant renamed by the rule, `err-too-big` written `ERR_TOO_BIG`, has none ([What the Lucid keeps](#what-the-lucid-keeps)). The comments are `//`, which the Clarity does not publish, and `lucidc fmt` keeps them; nothing else is written about the import, which the command's report sums up when it runs.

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
The type checker gives src/Vault.luc the interface of SP….vault.
In vault, `lucidc build` compiles the project and has Clarinet validate it.
```

The node gives the source, its version, the interface and the height. The contracts that the source names are fetched as `lucidc deps add` fetches them ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)), those it calls with their interfaces; `--api URL` names another node.

A contract of the same deployer, `.feed` in the original, is written `'SP….feed`: a project deployed from another address has no `.feed` of its own, and the id names the contract that the original called. The contract itself, `.vault`, stays `.vault`.

## The project

| File | Content |
|---|---|
| `lucid.json` | The manifest, pinned to this compiler, epoch 4.1, `"out_dir": "contracts"`, the contract under its deployment name, the dependencies with the height that published them ([The manifest](project.md#the-manifest)) |
| `src/Label.luc` | The contract in Lucid, laid out by `lucidc fmt`, where it comes from on its first line |
| `deps/` | The contracts that it names, each with its interface or its epoch and version beside it |
| `.gitignore` | `build/` |

## What the Lucid keeps

- **The published names.** Functions, parameters, variables, maps and tokens keep their Clarity names, through `@name("…")` where Lucid spells the name otherwise, `@name("getBalance") readonly fn get_balance`, `@name("TOTAL") state total`; a field keeps its name, between backticks when Lucid has no spelling for it; a contract, a function or a trait of another contract is written as that contract publishes it, `'SP….zvstBTC.getBalance()` ([Naming](naming.md)).
- **The constants** take the spelling of Lucid, `err-too-big` becoming `ERR_TOO_BIG`, a name without a separator uppercased whole, `sBTC` becoming `SBTC`: no other contract reads them. A rename that changes more than each `-` into `_` of a name in lowercase or in capitals says the name in the original above the declaration, `// sBTC in the original`. One whose spelling another constant or definition takes keeps its Clarity name through `@name`, `@name("sBTC") const SBTC_2`. The report lists them all (`constants`, [As JSON](#as-json)). `--keep-names` keeps every Clarity name, through `@name`.
- **The bindings** keep their names, in snake_case when they have capitals, `totalAmount` becoming `total_amount`; one that would start with `u` and a digit takes a `_` after the `u`, `U33dER` becoming `u_33d_er`, since Clarity reads `u33d-er` as a number ([Naming](naming.md#names-in-snake_case)).
- **The return types** come from the interface. Without one, the type checker infers them, the calls to another contract typed by that contract's interface; a function whose result nothing types stays Clarity.
- **The comments**, as `//` before the declaration or the statement that held them.

## Clarity blocks, migrations and refusals

What Lucid has no form for is kept whole in a `clarity { }` block, under a `// lucidc import:` line that says why: code run at deployment, an `as-contract` whose response is read, or a definition that the compiler refuses, with its message. The rest of the contract calls it by name ([Names, and Clarity written as is](guide-clarity.md#names-and-clarity-written-as-is)).

A form of Clarity 1 to 3 that Clarity 7 writes otherwise is migrated, under a `// lucidc import:` line that says what changed, above the statement or the block that holds it:

| Clarity 1–3 | Lucid | Why it is said |
|---|---|---|
| `block-height` | `block.tenure_height` | Since epoch 3.0, Clarity 1 and 2 read `block-height` as the tenure height |
| `(as-contract tx-sender)` | `contract.self` | Clarity 7 has no `as-contract`, and names the contract `current-contract` |
| `as-contract` | `as contract with all_assets_unsafe { … }` | Clarity 7 asks which assets the body may move: write them in place of `all_assets_unsafe`, which the warning `all-assets-unsafe` reports until you do ([Asset outflows](assets.md)) |

In a `clarity` block, they are written in Clarity 7: `tenure-height`, `current-contract`, `as-contract?`.

What has no exact form in Clarity 7 refuses the import, at its line, and nothing is written: `at-block`, which no Clarity since version 5 has; `get-block-info?` in Clarity 1 and 2, whose height is a tenure height since epoch 3.0, which no later form reads; `with-stacking`; a definition under a name that Clarity 7 reserves, and a method of a trait of the contract named like a primitive of Clarity 7, which refuses to define the trait; a parameter or a binding named like a definition; a binding named like a primitive of the original's own version, `len` or `err`, whose VM aborts the call where the binding runs; what Clarity 7 refuses and the original's version admitted, `default-to` whose default is a tuple of other fields than the optional's, or a call with another number of arguments than the function takes; a word that Clarity reads as a number, `u` and a digit, which only a file can hold (`u1x`), or a contract so named, `.u1-token`, which Clarity 1 named and Clarity 7 cannot.

```text
$ lucidc import SP….old
SP….old:3:1: error: the import is refused: `at-block` reads the state of a past block: Clarity 5 removed it, and no form of Clarity 7 reads the past
 3 | (define-read-only (then) (at-block (var-get checkpoint) (var-get n)))
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

## Checking the import

Before it writes, the import compiles the project as `lucidc build` does, Clarinet apart, and compares the interface that the type checker gives with the original's: the node's, or that of `--interface`, each constant of the original under the name that the import gave it. A difference refuses the import, and nothing is written; `--allow-abi-change` writes it anyway, the differences listed in the output. Without an interface, nothing is compared, and the output says so. Whether the interface is the original's is said by the output at the time of the import, never written in the project: an edit may change it.

Then, in the folder:

- `lucidc build` has Clarinet validate the project with its dependencies, and writes the Clarity to `contracts/`.
- That Clarity is not the original's: it is Clarity 7, written by lucidc. Compare their behaviour, with the tests of the original run against both, or the same calls in a simnet. `lucidc verify` compares a deployed contract with the project that built it, which an import did not.
- Read each `// lucidc import:` comment, a block or a migration, against the line of the original that it stands for; the report gives both lines (`notes`, [As JSON](#as-json)).
- `lucidc deps check` compares `deps/` with the node, and that the contracts recorded as not deployed still are not.

## Into a project

`--into lucid.json` converts the contract into the project of that manifest, in place of the Clarity that it replaces, rather than into a new folder. In a project that calls `SP….vault`, fetched by `lucidc deps add`:

```text
$ lucidc import SP….vault --into lucid.json
lucid.json: SP….vault, deployed in Clarity 2 at height 41, converted into the project at its id
  lucid.json: `SP….vault` among the contracts, written in Lucid
  src/Vault.luc: 9 definitions in Lucid, 0 in `clarity` blocks, 1 form run at deployment in blocks, 2 migrations
  deps/SP….feed.json: the interface of SP….feed, which the Lucid calls
  removed: deps/SP….vault.clar; the original stays on chain
  deps/SP….vault.json: the interface of the original, kept to compare with; no dependency
The type checker gives src/Vault.luc the interface of SP….vault.
`lucidc build` deploys it at SP….vault in Clarinet's simnet, in place of the original: the contracts that name it are unchanged. On chain, only the owner of SP… can deploy a contract there.
```

The Lucid goes to `src/`, named after the contract, its first line `// Imported from SP….vault.`, and its blocks, migrations and constants renamed said at their lines, as in a new project.

- **A deployed contract keeps its id.** Its entry moves from `dependencies` to `contracts`, named by the id, `{ "name": "SP….vault", "source": "src/Vault.luc" }`, and its source leaves `deps/`: the original stays on chain. Its interface stays, `deps/SP….vault.json` as served, which no entry lists and no build deploys: the playground compares the Lucid's with it. `lucidc build` deploys the Lucid at that id in Clarinet's simnet, in place of the original, which leaves the simnet: every contract that names `SP….vault`, in Lucid or in Clarity, is unchanged, and the dependencies of a project convert one by one ([Dependencies](project.md#dependencies)). On chain, only the owner of the address can deploy a contract at that id; deployed by another address, under another name, the Lucid is another contract, and the contracts that name `SP….vault` still call the original. In the Lucid, `.feed` and the contract itself are written by their ids, since Clarity reads `.feed` there as a contract of that address.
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

The [playground](https://bertho-zero.github.io/lucid/playground/) converts a contract with the same import, built into the page.

*New project*, *Convert a contract…*, takes the id of a deployed contract, `SP….v0-vault-sbtc`, or its Clarity, pasted, opened as a `.clar` or dropped anywhere on the page; for Clarity, its version, which the source does not say, the one its first line gives (`;; A counter (Clarity 2).`) or the last one chosen. A contract by its id is fetched from Hiro's API with the contracts that it names, as the command fetches it. The result is a new project named after the contract, as `lucidc import` writes it: the Lucid in the editor, the original beside it as a dependency of that project in the page, so that Clarinet validates both and the run panel calls both. A deployed contract stands at its id; a file as `NAME-original`, in the last epoch that takes its version, as the chain runs it today (4.0 for Clarity 1 to 6, 4.1 for Clarity 7), and not when it names a dependency that the simnet deploys later, which the page says. `lucidc import` does not write the original, and the download holds it. A refusal is said under the field, and nothing is made; *Cancel* leaves the project shown as it was.

- **Same interface.** The tab of the Clarity of the contract converted says *same interface* while the interface that the build gives it is the original's, the one beside it, or kept in `deps/` once the original has left the project, compared as the import compares them; so does a contract converted *In this project*. It is computed at each build, never written: an edit that changes the interface takes it away.
- **Lints on the original.** The warnings of lucidc and the lints of Clarinet in a contract as the conversion wrote it are what they find in the original, whose code the conversion keeps: the page counts them as *lints on the original*, in the line under the bar, in the verdict of Clarinet, above *Problems* and beside the file ([Warnings](warnings.md)). Once you edit the file, they are your warnings again.
- **Its dependencies.** They stay Clarity until *Convert all to Lucid* (below) converts them at their ids. The original, *original, read-only* in the list, leaves the project then rather than converts: its Lucid is there already, and an older Clarity cannot be deployed after Lucid in epoch 4.1 ([Into a project](#into-a-project)). Its interface stays, as that of each dependency converted, so that each tab keeps *same interface* while it is true.
- **Its link.** A contract converted from its id has the link `…/playground/#convert=SP….v0-vault-sbtc`, with `&deps` once its dependencies are converted, and the version of lucidc that converted it. Opened, the link fetches and converts it again: a deployed contract does not change, and the conversion is exact, so the project is the same; with another version of lucidc, the conversion is that of the page, which says so. Opened again in the same browser, it opens the project that it made. Once you edit it, the project has the link of any project; a contract converted from a file has that link from the start, or *Download* when it is too long.

*Convert to Lucid*, above a Clarity file in the editor, a dependency of a project or a `.clar` added with *New file*, converts it in two ways:

- *In this project*, as `--into` converts it: a deployed dependency keeps its id, and the run panel calls the Lucid there, in place of the original, so that the contracts that name it are unchanged; a file keeps its name. On chain, only the owner of the address can deploy a contract at that id: the simnet of the page deploys it there as `lucidc build` does in Clarinet's ([Into a project](#into-a-project)). *Undo* gives the project back.
- *In a new project*, *X (Lucid)*, the original beside it, as *Convert a contract…* makes one. *Back to* returns to the project converted from.

*Convert all to Lucid*, at the right of the heading *Dependencies* of any project, or beside the select of its files on a narrow screen, converts each deployed Clarity dependency at its id, as *In this project* converts it: the project that *Call a deployed contract…* makes, the contract and those that it names, becomes the same contracts in Lucid at their ids. It converts them in the order that Clarinet deploys them in, the contracts that use others first, where *In this project*, one at a time, refuses a contract that an older one uses until that one is converted; its count is the number that it converts. The line under the bar counts them, with *Cancel*; then one line says what was done, `Converted the 7 dependencies at their ids: 185 definitions, same interfaces`, and one *Undo* takes it all back. Until then the project is as it was, its editor read-only: a refusal or *Cancel* leaves it so, and a change of the project cancels it. It is not the default: a contract can have hundreds of dependencies.

A dependency whose name is the id of a deployed contract is imported from its id. The answers that the page already has are not asked again: a contract just fetched converts with no request. Any other Clarity file is imported as a file: the form asks its version, the one that a `.json` beside the file gives or that its first line says chosen already, and the name of the file is its deployment name unless `lucid.json` gives it one. *New project*, *Call a deployed contract…*, asks an id, and makes a project named after the contract once it is fetched, with the contracts that it names; *Add dependency* fetches one into a project. The source of a deployed contract is read-only in the editor, as `lucidc deps check` compares it with the node.

The line under the bar says what was done, `Converted v0-vault-sbtc: 153 definitions, same interface · 17 lints on the original`, with what was kept in Clarity or migrated, if anything, which the Lucid says at its lines. The simnet starts empty, not from the state of the contract on chain. A refusal of *Convert to Lucid* is said under the bar and stands in *Problems* at its line of the file, and the project stays as it was.

## As JSON

`--message-format json` writes what was done as one JSON object on standard output, `{"schema":1,"type":"import",…}`: the `compiler`, the `original` (`id` or `file`, `api`, `clarity_version`, `publish_height`), the `contract` and its `label`, the folder `out`, the `files` written, the `dependencies` as `lucid.json` lists them, the counts of `definitions` (`lucid`, `clarity`, `deployment`) and `migrations`, each of the `notes` (`kind`, `line` in the original, `lucid_line`, the line of the Lucid under its comment, `definition`, `reason`), the `comments` kept, the `constants` renamed or kept through `@name` (`name`, `lucid`, `published`, and `taken`, the spelling another took), and the `interface` check (`compared`, `same`, `differences`). An error is written as the JSON diagnostics of every command, on standard error, a refusal at its line with the origin `"import"` ([Diagnostics as JSON](project.md#diagnostics-as-json)).
