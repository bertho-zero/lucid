# Building a project

A project is a manifest, `lucid.json`, that lists the contracts written in Lucid and the Clarity contracts they call. This page starts a project, builds and checks it, searches the documentation, compiles a contract alone, adds dependencies, verifies a deployed contract, compares two interfaces of a contract, and reads the diagnostics.

## Starting a project

`lucidc new NAME` writes a project to start from into the folder `NAME`, which must be new or empty:

```text
$ lucidc new mytoken
mytoken: the template token, a SIP-010 fungible token; `lucidc build` in that folder compiles it
```

The folder holds `lucid.json`, the source `src/ClarityCoin.luc` and its test file `src/ClarityCoin.test.luc` ([Properties and invariants](properties.md)), a README, a `.gitignore` that leaves out `build/`, and an `AGENTS.md` for an agent ([Agents](agents.md#in-a-project)). `--template` chooses another example of the repository, whose Clarity is in [examples/clarity](../examples/clarity):

| Template | Contracts |
|---|---|
| `token`, the default | `clarity-coin`, a SIP-010 fungible token |
| `nft` | `collectible`, a SIP-009 NFT that its holder can list for sale |
| `marketplace` | `marketplace`, which sells `collectible` for `clarity-coin`, with both |
| `dao` | `dao`, which runs proposals as itself; `council`, an extension whose members submit them; `bootstrap`, its first proposal |

Deploying is Clarinet's job: `clarinet new .` in the folder makes it a Clarinet project as well, whose `Clarinet.toml` lists each file of `contracts/` ([Deploying on testnet](testnet.md)).

`lucidc import` starts a project from a Clarity contract instead, deployed or in a file, or converts one into a project ([Importing a Clarity contract](import.md)).

## Building

`lucidc build` compiles each contract of `lucid.json`, has Clarinet validate them together, writes the Clarity, and prints the path of the `Clarinet.toml` it generated, here under the folder `/home/me/mytoken`:

```text
$ lucidc build
/home/me/mytoken/build/4.1/gen-VJ7WrCArWSkK/Clarinet.toml
```

Clarinet 4.3.0 must be on the `PATH` ([installing it](getting-started.md#clarinet)), or named by `--clarinet PATH` or the `CLARINET` variable. That `Clarinet.toml` serves Clarinet's own commands, its console for one:

```text
$ clarinet console -m "$(lucidc build)" -e '(contract-call? .clarity-coin get-symbol)'
(ok "CC")
```

Clarinet checks the project in a chain of its own: the dependencies first, in the order of their `publish_height` on mainnet, then the contracts of the project; every address that deploys there holds 100,000,000 STX, as Clarinet's `deployer` does. The build keeps the plan of that chain beside its `Clarinet.toml`: `clarinet console -d` deploys it, where without `-d` Clarinet computes a plan of its own, as the Clarinet SDK does for tests ([A project with dependencies](guide-testing.md#a-project-with-dependencies)).

A build checks each contract in stages: its syntax and its imports, its names and its translation into Clarity, its types ([What the type checker checks](types.md#what-the-type-checker-checks)), then the warnings. Clarinet then analyses the Clarity with its dependencies, and its errors and lints are placed in the Lucid source ([Error messages](#error-messages)). Nothing is written until every stage has passed. `--manifest PATH` builds the project of another folder, and `lucidc build --help` lists the other options.

## The manifest

The manifest that `lucidc new` writes:

```json
{
  "lucidc": "0.23.0",
  "out_dir": "contracts",
  "deny_warnings": true,
  "contracts": [
    { "name": "clarity-coin", "source": "src/ClarityCoin.luc", "tests": ["src/ClarityCoin.test.luc"] }
  ]
}
```

| Field | Content |
|---|---|
| `contracts` | The contracts written in Lucid: the `name` they are deployed under, by which other contracts call them, their `source`, and their test files, `tests` ([Properties and invariants](properties.md)); the name may be the id of a deployed contract that the Lucid replaces ([A contract deployed at an id](#a-contract-deployed-at-an-id)) |
| `dependencies` | The contracts written in Clarity that they call, as `name` and `source` pairs ([Dependencies](#dependencies)), and those that `lucidc deps add` records as not deployed ([Fetching a deployed contract](#fetching-a-deployed-contract)) |
| `out_dir` | The folder where `lucidc build` writes the Clarity to publish, one `<name>.clar` per contract ([Build outputs](#build-outputs)) |
| `lucidc` | The exact version of the compiler that builds the project ([Pinning the compiler](#pinning-the-compiler)) |
| `deny_warnings` | `true` refuses a build that has a warning ([Making warnings blocking](warnings.md#making-warnings-blocking)) |
| `allow` | Warnings silenced in every contract, `["unused-private"]` ([Silencing a warning](warnings.md#silencing-a-warning)) |
| `doc_comments` | What the published Clarity keeps of the `///` doc comments: `"none"`, the default, `"summary"` or `"full"` ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)) |
| `epoch` | `"4.1"`, the only target and the default |
| `$schema` | The address of the JSON Schema of the manifest, for an editor; the build ignores it |

Paths are relative to the manifest, and the contracts may come in any order. A key is written in snake_case, and an unknown one is an error.

The JSON Schema of the manifest, [schemas/lucid.schema.json](../schemas/lucid.schema.json), is published at `https://bertho-zero.github.io/lucid/schemas/lucid.schema.json`. An editor that reads JSON Schemas completes and checks `lucid.json` with it, given that address in `"$schema"` or in its own settings; the VS Code extension applies it to every `lucid.json` ([Editors](editors.md#vs-code)).

## Build outputs

Each build writes a new folder, `build/4.1/gen-…/`, with the Clarity, the `Clarinet.toml` and the settings of the simnet. `build/4.1/CURRENT` names the last one, which replaces the previous only once it is complete: a build that fails leaves the previous one in place. A build keeps that previous one too, named by `build/4.1/PREVIOUS`, and removes the older ones, so the path that `lucidc build` prints stays valid until two more builds. Two builds at once are safe: each publishes its own folder, one after the other.

`build/` changes at each build and is not committed. The files to commit and deploy are those of `out_dir`, written once the build is published: here `contracts/clarity-coin.clar`, in the folder that a Clarinet project reads. The copy of a contract under `build/` holds after it the forms of its test files, marked for the simnet only; `out_dir` never holds them.

A build writes only the contracts that the manifest names. Another file of `out_dir` stays there, and `lucidc build --check` does not see it: a contract renamed or removed leaves its old `.clar`, which can still be deployed. Remove it with the contract.

## Checking the published Clarity

`lucidc build --check` compiles and validates the project as `lucidc build` does, then compares each file of `out_dir` with the Clarity compiled now, and writes nothing. A file that differs is reported at its first difference, by its absolute path, and the exit status is 1:

```text
$ lucidc build --check
/home/me/mytoken/contracts/clarity-coin.clar:5:39: error: differs from the Clarity compiled from /home/me/mytoken/src/ClarityCoin.luc
 5 | (define-constant ERR_OWNER_ONLY (err u999))
   |                                       ^^^^^
lucidc: error: 1 published file is not the Clarity compiled now: `lucidc build` rewrites it
```

It is the step of a continuous integration that keeps the committed Clarity equal to its sources ([Annotations in GitHub Actions](#annotations-in-github-actions)). For a contract compiled alone, `lucidc FILE.luc -o OUTPUT.clar --check` compares with `OUTPUT.clar`.

## Pinning the compiler

Another version of `lucidc` may write other Clarity for the same sources, so a project names the version that builds it, and any other version refuses it before reading a source. With `"lucidc": "0.22.0"` in the manifest:

```text
$ lucidc build
/home/me/mytoken/lucid.json:2:13: error: this project pins lucidc 0.22.0, and this is lucidc 0.23.0: another version may produce other Clarity. Build it with lucidc 0.22.0, or change the pin and review the differences with `lucidc build --check`
 2 |   "lucidc": "0.22.0",
   |             ^^^^^^^^
```

The pin is an exact version, never a range, so that the published Clarity can always be rebuilt byte for byte. To move to another compiler, change the pin, run `lucidc build`, and review the differences of `out_dir`.

## Checking without writing

`lucidc check` reports what `lucidc build` would report, Clarinet included, with the same exit status, and writes nothing: no build folder, no file of `out_dir`, nothing on standard output.

```bash
lucidc check                       # the project of lucid.json
lucidc check src/ClarityCoin.luc   # one contract, as lucidc FILE.luc compiles it
lucidc check src/lib/Math.luc      # a module alone
```

A file without `contract`, a module, is checked alone: read as a build reads it, with the modules it imports and the contracts it calls, given with `--dep` as for a contract, its functions type-checked against the types they declare, their `@error` lists compared with the errors they return, and its warnings reported. Its errors are those of every build that reads it, reported once, whatever number of contracts import it. What depends on the contract is checked in each contract that copies a function, then by Clarinet: whether a `readonly` function may call it, its names against those of the contract, and the `@allow` before `contract` that silences a warning of the copy ([Functions of a module](imports.md#functions-of-a-module)).

`lucidc check` is what an editor runs on a save ([Editors](editors.md)); `lucidc build --check` is what a continuous integration runs, as it compares the published files too. `lucidc test` checks the project likewise, then runs the properties and the invariants of its test files ([Running them](properties.md#running-them)).

### Fixing what is exact

`lucidc check --fix` first writes in the sources the suggestions of the diagnostics that are exact, then checks the project, or the contract given, and reports what remains, with the exit status of the check. A suggestion is exact when a reference names a declaration by its Clarity name: it is written under the Lucid name of that declaration, and the Clarity does not change. Here `total` is the name that `amount` publishes:

```lucid error
contract Counter {
    @name("total") state amount: uint = 0;

    public fn add(n: uint): Result<bool, uint> {
        amount = total + n;
        return ok(true);
    }
}
```

```text
$ lucidc check Counter.luc --fix
fixed Counter.luc: 1 name written as declared (lucid-name)
```

`total` becomes `amount`, and the check that follows finds nothing. A name that is only close to a declaration, `totl` for `total`, may stand for another one than the one meant: it stays for you to write. No declaration is renamed, since the name of a function, a parameter, a map, a variable, a token, a constant or a trait is published.

`--fix` edits the Lucid sources in the folder of the project, those of its contracts and the files they import, but those in `deps/` and the source of a contract deployed at an id; given a contract, `--fix` edits that file alone. A file that does not parse is left as it is, and so are two suggestions that overlap. The compiler stops a contract at its first error of names, so a suggestion that is not exact hides those after it: write it, then run `--fix` again. With `--message-format json`, what was fixed is one JSON object on standard output, `{"compiler":"…","files":[{"file":"Counter.luc","fixes":1,"kinds":{"lucid-name":1}}],"schema":1,"type":"fix"}`, and the diagnostics follow on standard error.

## The reference of a project

`lucidc doc` writes the reference of the contracts of `lucid.json` in Markdown, from their doc comments: their functions with their signatures and the errors they return, the catalogue of their errors by value, their storage. `lucidc doc FILE.luc` writes that of one contract, `-o FILE` writes it to a file, and `--message-format json` gives it as JSON ([The reference of a contract](documentation.md#the-reference-of-a-contract)). Given a module, `lucidc doc` writes its functions with their signatures and doc comments, and its constants; the reference of a contract leaves out the functions that it copies, which are private.

## Searching the documentation

`lucidc docs` searches and reads these pages, in the version of the compiler that runs it, without a network: for an agent writing Lucid, or for you offline. `lucidc mcp` gives them to an agent as tools, with the compiler ([Agents](agents.md)). `lucidc doc` is another command, which writes the reference of your own contracts.

```bash
lucidc docs search "unwrap!"              # the sections about it, and how Lucid writes it
lucidc docs search deny warnings in CI    # words need no quotes
lucidc docs read                          # the table of contents
lucidc docs read storage                  # a page
lucidc docs read storage#maps             # a section, with its subsections
```

- **A query** holds words, a name of Clarity or Solidity (`unwrap!`, `msg.sender`), an operator or an option (`--deny-warnings`). The search writes the Lucid of the names of Clarity and Solidity it holds, then the sections found, the first three in full: 6 by default, at most 15 with `--limit N`. A query that is an id gives that section; an empty query, or one that matches nothing, the table of contents.
- **An id** is a page and the anchor of a section on the site: `storage#maps` is [Maps](storage.md#maps). `read` also takes the address of a section, a diagnostic's `url`, and writes Markdown whose links to other pages are ids. Past about 6,000 tokens it stops, and says the `--offset N` that continues.
- **The pages about the project**, How Lucid is verified, The mainnet imported, the tests and the migration notes, are searched with `--scope all` only.
- **`--message-format json`** gives one JSON object, `"type": "docs-search"` with each section's `id`, `path`, `url`, `snippet` and, for the first three, its `markdown`; `"type": "docs-read"` with the `markdown` and the `next_offset` of a long page.

The site serves each page in Markdown too, at its address followed by `index.md`, `…/docs/storage/index.md`, which the page names in its head (`<link rel="alternate" type="text/markdown">`). [llms.txt](https://bertho-zero.github.io/lucid/llms.txt) lists those files, and [llms-full.txt](https://bertho-zero.github.io/lucid/llms-full.txt) holds the pages about the language, the guides, the compiler and the reference in one file.

## Compiling a single contract

`lucidc FILE.luc` compiles one contract without a manifest, has Clarinet validate it, and writes its Clarity to standard output, or with `-o` to a file:

```bash
lucidc src/ClarityCoin.luc -o clarity-coin.clar
```

- `--contract-name NAME` sets the deployment name; without it, the name of the `contract` block in kebab-case, `contract ClarityCoin` as `clarity-coin` ([Naming](naming.md)).
- `--dep NAME=FILE` gives a contract that this one calls, and can be repeated ([Dependencies](#dependencies)).
- `--doc-comments summary` or `full` publishes the doc comments, as `doc_comments` does in a project.
- `--deny-warnings`, `--message-format json` and `--clarinet PATH` work as for a project.

`lucidc --help` lists every option.

## Dependencies

A contract written in Clarity that a source calls is a dependency, given by its source: `--dep NAME=FILE.clar` for a contract compiled alone, or in the `dependencies` of `lucid.json` for a project. A local name, `service`, is a contract of the same deployer; `ADDRESS.name` keeps the address of a published contract.

```json
"dependencies": [
  { "name": "service", "source": "contracts/service.clar" }
]
```

The file `name.json` beside the `.clar` gives the epoch and the Clarity version of the contract: a published contract keeps its version forever, and Lucid calls one deployed in Clarity 2 as it is. The file is required for `ADDRESS.name`. It may be the interface of the contract, as a Stacks node or the Clarinet SDK gives it, and as `lucidc deps add` writes it. A Clarity source does not declare what its functions return: with only `clarity_version` and `epoch`, their results have no type for the type checker, and a literal without suffix next to one is left to Clarinet ([Integer literals](types.md#integer-literals)); the interface gives them their types. Its JSON Schema is [schemas/dependency.schema.json](../schemas/dependency.schema.json).

A contract written in Lucid is given by its source, `--dep NAME=File.luc`: it is compiled with the input and validated with it, and only the input is written. In a project, it belongs to `contracts`.

The boot contracts, `pox-5` among them, the sBTC token, registry and deposit, and the SIP traits need no dependency: the compiler knows them ([The contracts that Clarinet provides](imports.md#the-contracts-that-clarinet-provides)).

### A contract deployed at an id

A contract written in Lucid may be named by the id of a deployed contract, `SP….vault`, to replace that contract in the project. `lucidc import SP….vault --into lucid.json` converts a dependency so, and writes its source in `deps/`, with the other contracts that the project calls without owning them ([Converting into a project](import.md#converting-into-a-project)).

```json
"contracts": [
  { "name": "main", "source": "src/Main.luc" },
  { "name": "SP….vault", "source": "deps/Vault.luc" }
]
```

The build deploys it at that id in Clarinet's simnet, so every contract that names `SP….vault` calls the Lucid, unchanged; its Clarity is written to `out_dir` as `SP….vault.clar`. On chain, only the owner of the address can deploy a contract at that id; `lucidc own SP….vault` makes a copy of it a contract of the project, deployed from your address ([Making a contract yours](import.md#making-a-contract-yours)). In that contract, `.feed` would name a contract of the address `SP…`, not one of the project, so the compiler asks for its id, `'SP….feed`.

The build refuses the id when:

- a dependency has the same id;
- Clarinet deploys a contract there itself, a boot contract or the sBTC token;
- a Clarity dependency deployed in an earlier epoch uses the contract, to call it or for a trait: Clarinet deploys that dependency first, in its epoch, where the Lucid cannot be. Convert the dependency first.

## Fetching a deployed contract

`lucidc deps add ADDRESS.name` fetches a deployed contract from a Stacks node, with the contracts it calls, into `deps/`, and adds it to the `dependencies` of `lucid.json`:

```text
$ lucidc deps add SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal
deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar: SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal, published at height 328228
```

```json
{ "name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal", "source": "deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar", "publish_height": 328228 }
```

It writes the source and the interface beside it, and keeps the rest of `lucid.json` as it is. The node is Hiro's for the network of the address, or the one of `--api URL`. A contract that the project has in Lucid at its id ([A contract deployed at an id](#a-contract-deployed-at-an-id)) is neither fetched nor added.

A source may name a contract that was never deployed, as a value that it compares or stores: a token names the pool that will list it, a contract its next version. `lucidc deps add` records such a contract in `dependencies` instead of fetching it:

```text
SP….token-pool: not deployed, named by SP….token: recorded in `dependencies`, not fetched
```

```json
{ "name": "SP….token-pool", "deployed": false }
```

The build does not give it to Clarinet, which needs only the contracts that a source calls. The contract that you ask for must be deployed itself; otherwise nothing is written.

`lucidc deps check` fetches the dependencies again, compares them with their files, writes nothing, and fails if a file differs from what is deployed, or if a contract recorded as not deployed has been deployed since:

```text
$ lucidc deps check
1 dependency of lucid.json, as deployed
```

`lucidc deps add`, `lucidc deps check`, `lucidc verify`, `lucidc import` and `lucidc abi diff` are the only commands that use the network, through `curl` and over HTTPS only. A build reads the files, and names the command that fetches a missing one.

The [playground](https://bertho-zero.github.io/lucid/playground/) fetches the same way, from your browser: *Add dependency* writes what `lucidc deps add` writes, and *Call it from Lucid*, in *New project*, fetches a contract into a new project for the run panel to call. Its simnet starts empty, not from the state of the contract on chain.

## Verifying a deployed contract

`lucidc verify ADDRESS.name` says whether a deployed contract is the Clarity that the project compiles. It compiles the contract of `lucid.json` named like the id, fetches the deployed source from the node, and compares them:

```text
$ lucidc verify SP….clarity-coin
SP….clarity-coin: identical: the Clarity that lucidc 0.23.0 compiles from `clarity-coin` of lucid.json, byte for byte (1344 bytes), deployed in Clarity 7 at height …
```

The verdict is also the exit status:

| Verdict | Exit status | What it means |
|---|---|---|
| `identical` | 0 | The deployed source is the compiled Clarity, byte for byte, deployed in Clarity 7 |
| `equivalent` | 3 | The same code, comments, whitespace and the commas of tuples aside. It behaves the same, but each call that loads the contract pays for its length: the command says how many bytes more or fewer it costs |
| `different` | 2 | Another program, or the same text deployed in another version of Clarity. The command names the first definition that differs, and says whether the interface differs too |
| `converted` | 4 | A conversion of the deployed contract, which its first line names: its interface is the deployed one, and its bytes are not compared |

Only `identical` is a success; an error exits with 1. The verdict is that of the compiler that runs, so run the one that the manifest pins: any other refuses the project ([Pinning the compiler](#pinning-the-compiler)).

`--contract NAME` gives the contract of `lucid.json` deployed under another name, `token` for `SP….token-v2`.

The comparison uses the `doc_comments` of `lucid.json`: a doc comment is a comment in the Clarity, so another mode changes the bytes but not the code. When the verdict is `equivalent`, the command compiles the contract in the other modes, and says which one gives the deployed bytes:

```text
identical with "doc_comments": "full"; the manifest says "none"
```

Set that mode in `lucid.json` to get `identical`.

A contract converted by `lucidc import` starts with `// Imported from SP….vault.`. Verified against that id, its bytes are not compared: they are Clarity that lucidc wrote, never the original's. Its interface is compared with the deployed one, as the import compared them, each constant under the name that the import gave it ([Importing a Clarity contract](import.md#checking-the-import)):

```text
$ lucidc verify SP….vault
SP….vault: converted: `vault` of lucid.json, imported from it, has its interface, each constant under the name that the import gave it; a conversion is Clarity written by lucidc, not the bytes deployed, which are not compared: compare their behaviour by running the same calls on both
```

Once an edit changes its interface, the verdict is `different`, and each change is listed with its class, `breaking` or `compatible`, as `lucidc abi diff` classes it ([Comparing two interfaces](#comparing-two-interfaces)). Neither verdict says that the two contracts behave the same: run the same calls on both.

`--message-format json` writes the verdict as one JSON object on standard output, `{"schema":1,"type":"verify",…}`:

| Key | Content |
|---|---|
| `id`, `contract` | The id verified, and the name of the contract in `lucid.json` |
| `verdict`, `compiler` | The verdict, and the version of lucidc |
| `doc_comments` | `manifest`, the mode of `lucid.json`, and `identical_with`, the mode that gives the deployed bytes, or `null` |
| `bytes` | The length of each text: `deployed`, `compiled` |
| `deployed` | What the node gave: `clarity_version`, `epoch`, `publish_height` |
| `first_difference` | `definition`, `deployed_line`, `compiled_line`, or `null` |
| `interface_differs` | Whether the interface differs |
| `converted` | Whether the contract is a conversion of the deployed one, verified by its interface |
| `interface_changes` | For a conversion, each change of its interface, as `lucidc abi diff` gives it; `null` otherwise |

An error is written as the JSON diagnostics of every command, on standard error ([Diagnostics as JSON](#diagnostics-as-json)).

## Comparing two interfaces

`lucidc abi diff OLD NEW` says whether NEW can stand wherever OLD stood: whether the contracts and the transactions that call OLD still work with NEW. Run it before deploying a new version of a contract:

```text
$ lucidc abi diff SP….token src/Token.luc
SP….token → src/Token.luc: compatible
compatible: the function `mint`, which the old has not
compatible: the function `deposit`: the parameter 1, `memo: Buff<32>` in the old, `memo: Buff<64>` in the new
compatible: the function `tag`: the result, `Result<Ascii<10>, uint>` in the old, `Result<Ascii<3>, uint>` in the new
```

Each side is one of:

| Side | What is compared |
|---|---|
| `ADDRESS.name` | The deployed contract: the interface that the node serves, and the traits that its source implements. The node is found as for `lucidc verify`, or given by `--api URL` |
| `FILE.json` | An interface in Clarinet's format, such as the one that `lucidc deps add` writes beside a dependency. It does not say the traits, which are then not compared |
| `FILE.luc` | The contract of the project of `--manifest` (default `lucid.json`) whose source is that file, compiled as `lucidc build` compiles it, Clarinet apart; a file that the manifest does not list is compiled alone |

A Clarity source is refused: it does not give the result types of its functions, so give its interface.

A change is breaking when a caller of OLD may fail on NEW. The rule is the one by which Clarity 7 checks that a contract conforms to a trait: a parameter may take more, a result may give less.

| Change | Class |
|---|---|
| A public or read-only function removed, or its access changed, either way | breaking |
| Another number of parameters, or a parameter that no longer takes what it took | breaking |
| A result that the old type does not admit | breaking |
| A map, a variable or a token removed; the type of a map, a variable or a non-fungible token changed; a variable become a constant, or the reverse | breaking |
| An item added; a parameter renamed or widened; a result narrowed | compatible |
| A constant removed, renamed or of another type | compatible |
| A trait that the contract no longer declares | compatible |

- **An access changed breaks callers either way.** A transaction cannot call a read-only function, and a read-only function cannot call a public one.
- **No caller reaches a private function or a constant.** No other contract and no transaction can call a private function or read a constant. A constant renamed to its Lucid spelling, `err-no-interest` to `ERR_NO_INTEREST`, is reported with the way to keep its name: `@name("err-no-interest")` before it ([Naming](naming.md)).
- **A trait declared is a claim.** Clarity 7 admits a contract where a trait is expected by the signatures of its functions, whether it declares the trait or not. A trait no longer declared is reported; whether its functions still conform is what their own changes say.
- **The values of the constants are not compared**: no interface holds them. An error renumbered is invisible here; the reference of `lucidc doc` shows it ([The reference of a project](#the-reference-of-a-project)).

The verdict is also the exit status:

| Verdict | Exit status | What it means |
|---|---|---|
| `same` | 0 | The same interface |
| `compatible` | 3 | Only compatible changes |
| `breaking` | 2 | At least one breaking change |

An error exits with 1. A step of continuous integration that refuses only a breaking change tests for 2.

`--message-format json` writes one object on standard output, `{"schema":1,"type":"abi-diff",…}`:

| Key | Content |
|---|---|
| `old`, `new` | Each side: `input`, as given; `kind`, `deployed`, `interface` or `lucid`; `contract`, the id deployed or the contract of the Lucid source, or `null` |
| `verdict`, `compiler` | The verdict, and the version of lucidc |
| `changes` | Each change: `item` (`function`, `map`, `variable`, `constant`, `token` or `trait`), `name`, `change` (`removed`, `added`, `access`, `parameters`, `parameter`, `result`, `type` or `renamed`), `class`, `text`, and the item on each side, `old` and `new`, in Clarinet's format |
| `traits` | `compared`: whether both sides say the traits that they implement |

## Error messages

The compiler writes its diagnostics to standard error, in the format of gcc and clang: the file, the line and the column, `error:` and the message, then the line of the source with what the error is about underlined. A warning has `warning[name]:` instead of `error:` ([Warnings](warnings.md)).

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    readonly fn balance(who: principal): uint {
        return balances[who];
    }
}
-->
```text
Vault.luc:5:16: error: return type: `balance` is declared to return uint, but this value is of type uint?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`
 5 |         return balances[who];
   |                ^^^^^^^^^^^^^
```

When Clarinet refuses the generated Clarity, its error stands at the Lucid that produced it, and its message, Clarinet's own, starts with `generated contract:`. Here a `clarity` block names a function by its Lucid name, where Clarity knows it as `is-good`:

<!-- lucid program Ratings.luc
contract Ratings {
    readonly fn is_good(score: uint): bool {
        return score > 0;
    }

    readonly fn all_good(scores: List<uint, 4>): List<bool, 4> {
        return clarity<List<bool, 4>> { (map is_good scores) };
    }
}
-->
```text
Ratings.luc:7:41: error: generated contract: use of illegal / unresolved function 'is_good
 7 |         return clarity<List<bool, 4>> { (map is_good scores) };
   |                                         ^^^^^^^^^^^^^^^^^^^^
```

A syntax error does not hide the rest of the file: the parser goes on at the next declaration, and reports its errors too.

```lucid error
contract Counter {
    state count: uint = 0;

    public fn bump(): Result<bool, uint> {
        count = count + ;
        return ok(true);
    }

    readonly fn twice(): uint {
        return count * 2
    }
}
```

```text
Counter.luc:5:25: error: expected an expression, found `;`
 5 |         count = count + ;
   |                         ^
Counter.luc:11:5: error: expected `;`, found `}`
 11 |     }
    |     ^
```

The warnings follow the errors of a compilation that fails:

```lucid error
contract Total {
    state total: uint = 0;

    readonly fn doubled(): uint {
        let previous = total;
        return total + "2";
    }
}
```

```text
Total.luc:6:24: error: `+` expects integers (int or uint), found Ascii<1>
 6 |         return total + "2";
   |                        ^^^
Total.luc:5:13: warning[unused-binding]: `previous` is never read; to ignore the value on purpose, write `_previous` or `_`
 5 |         let previous = total;
   |             ^^^^^^^^
```

An error of the manifest stands at its place in `lucid.json`, like an error of a source: a key that the manifest does not know, a value of the wrong type, a source that does not exist, a name given twice. Here `deny_warnings` lacks its `s`:

```text
$ lucidc build
/home/me/mytoken/lucid.json:4:3: error: unknown field `deny_warning`, expected one of `$schema`, `epoch`, `contracts`, `dependencies`, `deny_warnings`, `allow`, `out_dir`, `lucidc`, `doc_comments`
 4 |   "deny_warning": true,
   |   ^^^^^^^^^^^^^^
```

An error that has no position, on the command line or a file that cannot be read, starts with the name of the compiler:

```text
lucidc: error: unknown option `--output-dir`
lucidc: error: Missing.luc: No such file or directory (os error 2)
```

## Diagnostics as JSON

`--message-format json` writes each diagnostic as one JSON object per line, for an editor or a script. It works on `lucidc FILE.luc`, `lucidc build`, `lucidc check`, `lucidc test` and `lucidc doc`, which also writes the reference as JSON; the diagnostics still go to standard error, and the exit status does not change.

Every object that `--message-format json` writes, a diagnostic or the report of a command on standard output, has its JSON Schema in [schemas/output.schema.json](../schemas/output.schema.json), published at `https://bertho-zero.github.io/lucid/schemas/output.schema.json`: one definition for each `type`, with the fields that lucidc writes. It is open, as the `schema` field below says: an object may hold a field that it does not name, which a reader ignores.

<!-- lucid program Counter.luc
contract Counter {
    state total: uint = 0;

    public fn add(amount: uint): Result<bool, uint> {
        total = totl + amount;
        return ok(true);
    }
}
-->
```json
{"schema":1,"type":"diagnostic","severity":"error","name":null,"code":null,"url":null,"origin":"names","message":"unknown value `totl`; close name: state variable `total` (line 2)","file":"Counter.luc","range":{"start":{"line":5,"column":17,"offset":117},"end":{"line":5,"column":21,"offset":121}},"suggestions":[{"message":"write `total`","range":{"start":{"line":5,"column":17,"offset":117},"end":{"line":5,"column":21,"offset":121}},"replacement":"total","exact":false}],"related":[{"message":"the state variable `total` is declared here","file":"Counter.luc","range":{"start":{"line":2,"column":11,"offset":29},"end":{"line":2,"column":16,"offset":34}}}],"rendered":"Counter.luc:5:17: error: unknown value `totl`; close name: state variable `total` (line 2)\n 5 |         total = totl + amount;\n   |                 ^^^^"}
```

| Field | Content |
|---|---|
| `schema` | `1`. It changes only if a field changes its meaning or goes; a new field may be added, so a reader ignores the fields it does not know |
| `severity` | `"error"` or `"warning"` |
| `name` | The name of a warning, the one that `@allow` takes; `null` for an error |
| `code` | What the diagnostic is, under a name that does not change when its message is reworded: the name of a warning, the code of an error that has one (below), `null` for any other error |
| `url` | The address of the section of the documentation that describes the diagnostic, for a warning and an error with a code: `https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding`; `null` for any other error |
| `origin` | The stage that produced the diagnostic (below) |
| `message` | The message, as the human format writes it |
| `file`, `range` | The file, and the `start` and `end` of what the diagnostic is about: `line` and `column` from 1, the column in characters, and `offset` in bytes from 0, `end` excluded; `null` without a position |
| `suggestions` | Edits that fix the diagnostic: the name to write in place of the `range`, its `replacement`, and whether it is `exact`, the edit that [`lucidc check --fix`](#fixing-what-is-exact) writes |
| `related` | Other places that the diagnostic names, such as that declaration |
| `rendered` | The diagnostic in the human format |

| `origin` | What produced the diagnostic |
|---|---|
| `"cli"` | The command line: an option, an input file, a dependency of `--dep` |
| `"project"` | The manifest, its fields and the files it names |
| `"syntax"` | The lexer and the parser |
| `"imports"` | The files that a source imports |
| `"names"` | A name that names nothing in scope, or that is not written as declared |
| `"lowering"` | The translation into Clarity: a form refused, the depth of the Clarity, a doc comment that cannot be published |
| `"types"` | The type checker, recursion included |
| `"lint"` | The warnings of Lucid, and the refusal of `--deny-warnings` |
| `"clarinet"` | Clarinet: an error in the generated contract or a dependency, a relayed lint, a failure to run it |
| `"check"` | `--check` of `lucidc`, `lucidc build` and `lucidc fmt`: a file that differs |
| `"format"` | A fault of the formatter, which leaves the file as it is |
| `"import"` | `lucidc import`: a form of the Clarity imported that Clarity 7 cannot write, at its line, and an interface that is not the original's |
| `"test"` | `lucidc test`: a property or an invariant that fails or is never checked, and Rendezvous missing, of another version or stopped |

A compilation stops at the first stage that refuses it, in the order of the table, so a program refused for its form has no error of `types`.

| `code` | The error |
|---|---|
| `"arity"` | A call or a form given another number of arguments than it takes: `g(1)` for `fn g(a: uint, b: uint)`, `ok(1, 2)`, `xs.len(1)` |
| `"default-fields"` | `x ?? d` where what `x` holds and `d` are tuples of other fields, or optionals of such tuples |
| `"tuple-fields"` | Two values that need a common type, whose tuples have other fields, one the fields of the other and more: the branches of `if` or `match`, the elements of a list, `==`, `append`, `concat`, an exit value |
| `"fold-initial"` | `xs.fold(f, a) ?? d` where `d` fits the result of `f` but not `a`, which an empty `xs` gives; `fold` whose `a` and result have no common type |
| `"empty-element"` | `replace_at` on a buffer or a string given an empty element, `0x` or `""` |
| `"propagation-always-ok"` | `?` on a response that is always `ok(…)`, whose error type is undetermined |
| `"property"` | A property that fails on a case, in `lucidc test`; one that is never checked has `null` |
| `"invariant"` | An invariant that fails after a sequence of calls, in `lucidc test`; one that is never checked has `null` |

## Annotations in GitHub Actions

The first line of a diagnostic keeps the form `file:line:column: error: message` so that a problem matcher can read it. [.github/lucidc-problem-matcher.json](../.github/lucidc-problem-matcher.json) turns each diagnostic of a step into an annotation of the run, at its file and line, with the name of a warning as its code:

```yaml
- name: Build, diagnostics as annotations
  run: |
    echo "::add-matcher::.github/lucidc-problem-matcher.json"
    code=0
    lucidc build --check --deny-warnings || code=$?
    echo "::remove-matcher owner=lucidc::"
    echo "::remove-matcher owner=lucidc-global::"
    exit "$code"
```

Register it around the steps that build the project, not around those that print refused programs on purpose. GitHub shows at most 10 error and 10 warning annotations per step; the log keeps them all.
