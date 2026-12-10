# Building a project

A project is a manifest, `lucid.json`, that lists the contracts written in Lucid and the Clarity contracts they call. This page starts a project, builds and checks it, compiles a contract alone, adds dependencies, verifies a deployed contract, and reads the diagnostics.

## Starting a project

`lucidc new NAME` writes a project to start from into the folder `NAME`, which must be new or empty:

```text
$ lucidc new mytoken
mytoken: the template token, a SIP-010 fungible token; `lucidc build` in that folder compiles it
```

The folder holds `lucid.json`, the source `src/ClarityCoin.luc`, a README and a `.gitignore` that leaves out `build/`. `--template` chooses another example of the repository, whose Clarity is in [examples/clarity](../examples/clarity):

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

Clarinet 4.2.0 must be on the `PATH` ([download](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0)), or named by `--clarinet PATH` or the `CLARINET` variable. That `Clarinet.toml` serves Clarinet's own commands, its console for one:

```text
$ clarinet console -m "$(lucidc build)" -e '(contract-call? .clarity-coin get-symbol)'
(ok "CC")
```

A build checks each contract in stages: its syntax and its imports, its names and its translation into Clarity, its types ([What the type checker checks](types.md#what-the-type-checker-checks)), then the warnings. Clarinet then analyses the Clarity with its dependencies, and its errors and lints are placed in the Lucid source ([Error messages](#error-messages)). Nothing is written until every stage has passed. `--manifest PATH` builds the project of another folder, and `lucidc build --help` lists the other options.

## The manifest

The manifest that `lucidc new` writes:

```json
{
  "lucidc": "0.17.0",
  "out_dir": "contracts",
  "deny_warnings": true,
  "contracts": [
    { "name": "clarity-coin", "source": "src/ClarityCoin.luc" }
  ]
}
```

| Field | Content |
|---|---|
| `contracts` | The contracts written in Lucid: the `name` they are deployed under, by which other contracts call them, and their `source`; a name may be the id of a deployed contract that the project replaces, deployed at that id ([A contract deployed at an id](#a-contract-deployed-at-an-id)) |
| `dependencies` | The contracts written in Clarity that they call, as `name` and `source` pairs ([Dependencies](#dependencies)), and those that `lucidc deps add` records as not deployed ([Fetching a deployed contract](#fetching-a-deployed-contract)) |
| `out_dir` | The folder where `lucidc build` writes the Clarity to publish, one `<name>.clar` per contract ([Build outputs](#build-outputs)) |
| `lucidc` | The exact version of the compiler that builds the project ([Pinning the compiler](#pinning-the-compiler)) |
| `deny_warnings` | `true` refuses a build that has a warning ([Making warnings blocking](warnings.md#making-warnings-blocking)) |
| `allow` | Warnings silenced in every contract, `["unused-private"]` ([Silencing a warning](warnings.md#silencing-a-warning)) |
| `doc_comments` | What the published Clarity keeps of the `///` doc comments: `"none"`, the default, `"summary"` or `"full"` ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)) |
| `epoch` | `"4.1"`, the only target and the default |

Paths are relative to the manifest, and the contracts may come in any order. A key is written in snake_case, and an unknown one is an error.

## Build outputs

Each build writes a new folder, `build/4.1/gen-…/`, with the Clarity, the `Clarinet.toml` and the settings of the simnet. `build/4.1/CURRENT` names the last one, which replaces the previous only once it is complete: a build that fails leaves the previous one in place. A build keeps that previous one too, named by `build/4.1/PREVIOUS`, and removes the older ones, so the path that `lucidc build` prints stays valid until two more builds. Two builds at once are safe: each publishes its own folder, one after the other.

`build/` changes at each build and is not committed. The files to commit and deploy are those of `out_dir`, written once the build is published: here `contracts/clarity-coin.clar`, in the folder that a Clarinet project reads.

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

Another version of `lucidc` may write other Clarity for the same sources, so a project names the version that builds it, and any other version refuses it before reading a source. With `"lucidc": "0.16.0"` in the manifest:

```text
$ lucidc build
/home/me/mytoken/lucid.json:2:13: error: this project pins lucidc 0.16.0, and this is lucidc 0.17.0: another version may produce other Clarity. Build it with lucidc 0.16.0, or change the pin and review the differences with `lucidc build --check`
 2 |   "lucidc": "0.16.0",
   |             ^^^^^^^^
```

The pin is an exact version, never a range, so that the published Clarity can always be rebuilt byte for byte. To move to another compiler, change the pin, run `lucidc build`, and review the differences of `out_dir`.

## Checking without writing

`lucidc check` reports what `lucidc build` would report, Clarinet included, with the same exit status, and writes nothing: no build folder, no file of `out_dir`, nothing on standard output.

```bash
lucidc check                       # the project of lucid.json
lucidc check src/ClarityCoin.luc   # one contract, as lucidc FILE.luc compiles it
```

`lucidc check` is what an editor runs on a save ([Editors](editors.md)); `lucidc build --check` is what a continuous integration runs, as it compares the published files too.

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

The file `name.json` beside the `.clar` gives the epoch and the Clarity version of the contract: a published contract keeps its version forever, and Lucid calls one deployed in Clarity 2 as it is. The file is required for `ADDRESS.name`. A dependency whose source, or whose `.json` for `ADDRESS.name`, is missing refuses the build, at its `source` in the manifest. It may be the interface of the contract, as a Stacks node or the Clarinet SDK gives it: a Clarity source does not declare what its functions return, and the interface gives those types to the type checker.

A contract written in Lucid is given by its source, `--dep NAME=File.luc`: it is compiled with the input and validated with it, and only the input is written. In a project, it belongs to `contracts`.

The boot contracts, `pox-5` among them, the sBTC token, registry and deposit, and the SIP traits need no dependency: the compiler knows them ([The contracts that Clarinet provides](imports.md#the-contracts-that-clarinet-provides)).

### A contract deployed at an id

A contract written in Lucid may be named by the id of a deployed contract, `SP….vault`: it replaces that contract in the project, which `lucidc import SP….vault --into lucid.json` writes from a dependency ([Converting into a project](import.md#converting-into-a-project)).

```json
"contracts": [
  { "name": "main", "source": "src/Main.luc" },
  { "name": "SP….vault", "source": "src/Vault.luc" }
]
```

The build deploys it at that id, in Clarinet's simnet, as it deploys a dependency: every contract that names `SP….vault` calls the Lucid, unchanged, and the Clarity is written to `out_dir` as `SP….vault.clar`. Clarinet lints no dependency, and does not report the errors of one, which the stages of Lucid have checked. In the contract, `.name` names a contract of that address, as Clarity reads it, which the compiler refuses: write its id. On chain, only the owner of the address can deploy a contract at that id. A dependency of the same id, or an id where Clarinet deploys a contract itself, a boot contract or the sBTC token, refuses the build; so does a Clarity dependency deployed in an earlier epoch that uses it, to call it or for a trait, which Clarinet deploys first and cannot move to epoch 4.1, which takes Clarity 7 only: convert that dependency first ([Converting into a project](import.md#converting-into-a-project)).

## Fetching a deployed contract

`lucidc deps add ADDRESS.name` fetches a deployed contract from a Stacks node, with the contracts it calls, into `deps/`, and adds it to the `dependencies` of `lucid.json`:

```text
$ lucidc deps add SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal
deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar: SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal, published at height 328228
```

```json
{ "name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal", "source": "deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar", "publish_height": 328228 }
```

It writes the source and the interface beside it, and keeps the rest of `lucid.json` as it is. The node is Hiro's for the network of the address, or the one of `--api URL`. A contract that the project has in Lucid, deployed at its id ([A contract deployed at an id](#a-contract-deployed-at-an-id)), is neither fetched nor added.

A source may name a contract that was never deployed, as a value that it compares or stores: a token names the pool that will list it, a contract its next version. Clarity lets it, and so does `lucidc deps add`, which records the contract in `dependencies` instead of fetching it, wherever the source names it, a value or an argument of a call, since the chain deployed that source without the contract:

```text
SP….token-pool: not deployed, named by SP….token: recorded in `dependencies`, not fetched
```

```json
{ "name": "SP….token-pool", "deployed": false }
```

The build does not give it to Clarinet, which needs only the contracts that a source calls. Only the contract that you ask for must be deployed: otherwise nothing is written. The contracts named inside a tuple are followed too, `{ pool: 'SP….pool, … }`. When a dependency names one of the contracts of the project at the address that deploys the project in Clarinet's simnet (`ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM`), the build gives Clarinet the contract being built at that id, not the version that the node has.

`lucidc deps check` fetches the dependencies again, compares them with their files, writes nothing, and fails if a file differs from what is deployed, or if a contract recorded as not deployed has been deployed since:

```text
$ lucidc deps check
1 dependency of lucid.json, as deployed
```

These two commands, `lucidc verify` and `lucidc import` are the only ones that use the network, through `curl`; a build reads the files, and names the command that fetches a missing one.

The [playground](https://bertho-zero.github.io/lucid/playground/) fetches the same way. *Add dependency* takes the id, and writes what `lucidc deps add` writes; a dependency that `lucid.json` names but the project lacks offers *Fetch* beside its error, which writes its files where its entry says. Your browser asks Hiro's API of the network of the address, and the page writes nothing until every contract is fetched: a refusal, an error of the network or *Cancel* leaves the project as it was. *New project*, *Call a deployed contract…*, asks an id and fetches the contract into a new project, named after it and made once it is fetched, for the run panel to call; its simnet starts empty, not from the state of the contract on chain. A link `…/playground/#deployed=SP….name` opens that form with the id filled in, and nothing is fetched until you press *Fetch*. In the list of files, the dependencies stand under their own heading, a deployed contract by its name, its source read-only; the interface beside each is kept, as `lucidc deps add` writes it, and left out of the list. *Convert to Lucid*, above the contract fetched, writes it in Lucid as `lucidc import` does, in the project at its id or in a new project ([In the playground](import.md#in-the-playground)).

## Verifying a deployed contract

`lucidc verify ADDRESS.name` says whether a deployed contract is the Clarity that the project compiles. It compiles the contract of `lucid.json` whose name is the name of the id, as `lucidc build` compiles it but without Clarinet, which does not change the text; it fetches the source deployed and its Clarity version from the node, as `lucidc deps add` does; and it compares them:

```text
$ lucidc verify SP….clarity-coin
SP….clarity-coin: identical: the Clarity that lucidc 0.17.0 compiles from `clarity-coin` of lucid.json, byte for byte (1344 bytes), deployed in Clarity 7 at height …
```

The verdict is also the exit status, so that a script tells them apart:

| Verdict | Exit status | What it means |
|---|---|---|
| `identical` | 0 | The source deployed is the Clarity compiled, byte for byte, deployed in Clarity 7 |
| `equivalent` | 3 | The same tokens of Clarity, comments, whitespace and the commas of tuples aside: the same code, which behaves the same. Each call that loads a contract pays for its length, in `read_length` and in runtime, so the command says how many bytes more or fewer the deployed contract costs |
| `different` | 2 | Another program: the command names the first definition that differs, `define-public transfer`, with its line in each text, and says whether the interface differs too, compared with the one that the type checker infers. The same text deployed in another version of Clarity is different too, since that version may read it otherwise |

Only `identical` is a success. An error exits with 1: a contract that the node does not have, the network, a project that does not compile.

The verdict is that of the compiler that runs, so it must be the one that the manifest pins: another version refuses the project with the message of `lucidc build` ([Pinning the compiler](#pinning-the-compiler)). Without a pin, a verdict other than `identical` reminds you that another version may have compiled the deployed contract.

`--contract NAME` gives the contract of `lucid.json` deployed under another name, `token-v2` for the contract that the manifest names `token`. A contract that the manifest names by the id itself is the one compared, before the one named `token`.

The comparison uses the `doc_comments` of `lucid.json`. A doc comment is a comment in the Clarity, so another mode gives the same tokens in other bytes: when the verdict is `equivalent`, the command compiles the contract in the two other modes, and says which one gives the bytes deployed:

```text
identical with "doc_comments": "full"; the manifest says "none"
```

The verdict stays `equivalent` until `lucid.json` says `"doc_comments": "full"`.

`--message-format json` writes the verdict as one JSON object on standard output, `{"schema":1,"type":"verify",…}`: the `id` and the `contract`, the `verdict`, the `compiler`, `doc_comments` with the mode of the manifest and `identical_with`, the length of each text in `bytes`, what the node gave in `deployed` (`clarity_version`, `epoch`, `publish_height`), `first_difference` (`definition`, `deployed_line`, `compiled_line`), or `null`, and `interface_differs`. An error is written as the JSON diagnostics of every command, on standard error ([Diagnostics as JSON](#diagnostics-as-json)).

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
/home/me/mytoken/lucid.json:4:3: error: unknown field `deny_warning`, expected one of `epoch`, `contracts`, `dependencies`, `deny_warnings`, `allow`, `out_dir`, `lucidc`, `doc_comments`
 4 |   "deny_warning": true,
   |   ^^^^^^^^^^^^^^
```

An error that has no position, on the command line or a file that cannot be read, starts with the name of the compiler:

```text
lucidc: error: unknown option `--output-dir`
lucidc: error: Missing.luc: No such file or directory (os error 2)
```

## Diagnostics as JSON

`--message-format json` writes each diagnostic as one JSON object per line, for an editor or a script. It works on `lucidc FILE.luc`, `lucidc build` and `lucidc check`; the diagnostics still go to standard error, and the exit status does not change.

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
{"schema":1,"type":"diagnostic","severity":"error","name":null,"origin":"names","message":"unknown value `totl`; close name: state variable `total` (line 2)","file":"Counter.luc","range":{"start":{"line":5,"column":17,"offset":117},"end":{"line":5,"column":21,"offset":121}},"suggestions":[{"message":"write `total`","range":{"start":{"line":5,"column":17,"offset":117},"end":{"line":5,"column":21,"offset":121}},"replacement":"total"}],"related":[{"message":"the state variable `total` is declared here","file":"Counter.luc","range":{"start":{"line":2,"column":11,"offset":29},"end":{"line":2,"column":16,"offset":34}}}],"rendered":"Counter.luc:5:17: error: unknown value `totl`; close name: state variable `total` (line 2)\n 5 |         total = totl + amount;\n   |                 ^^^^"}
```

| Field | Content |
|---|---|
| `schema` | `1`. It changes only if a field changes its meaning or goes; a new field may be added, so a reader ignores the fields it does not know |
| `severity` | `"error"` or `"warning"` |
| `name` | The name of a warning, the one that `@allow` takes; `null` for an error |
| `origin` | The stage that produced the diagnostic (below) |
| `message` | The message, as the human format writes it |
| `file`, `range` | The file, and the `start` and `end` of what the diagnostic is about: `line` and `column` from 1, the column in characters, and `offset` in bytes from 0, `end` excluded; `null` without a position |
| `suggestions` | Edits that fix the diagnostic: the name to write, for a name close to one declared |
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

A compilation stops at the first stage that refuses it, in the order of the table, so a program refused for its form has no error of `types`.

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
