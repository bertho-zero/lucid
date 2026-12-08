# Building a project: `lucid.json`, outputs and dependencies

A project is a manifest, `lucid.json`, the contracts written in Lucid that it lists, and the Clarity contracts they call. This page shows how to start one, build it, check it without writing, compile a contract alone, add dependencies, and read the error messages.

## Starting a project: `lucidc new`

`lucidc new NAME` writes a project to start from into the folder `NAME`, which must be new or empty. `lucidc build` then compiles it:

```bash
lucidc new mytoken
cd mytoken && lucidc build
```

The project holds:

- `lucid.json`, pinned to the compiler that wrote it, with `"out_dir": "contracts"` and `"deny_warnings": true`;
- its Lucid sources, in `src/`;
- a `.gitignore` that leaves out `build/`;
- a short README.

`--template` chooses the sources. They are examples of the compiler, and compile to the Clarity of [examples/clarity](../examples/clarity):

| Template | Contracts |
|---|---|
| `token`, the default | `clarity-coin`, a SIP-010 fungible token |
| `nft` | `collectible`, a SIP-009 NFT that its holder can list for sale |
| `marketplace` | `marketplace`, which sells `collectible` for `clarity-coin`, with both |
| `dao` | `dao`, which runs proposals as itself; `council`, an extension whose members submit them; `bootstrap`, its first proposal |

The default is the token: one contract, the most common first one, which the marketplace builds on. Deploying is Clarinet's job: `clarinet new .` in the folder makes it a Clarinet project as well, whose `Clarinet.toml` then lists each file of `contracts/` ([Deploying on testnet](testnet.md)).

## Building a project: `lucidc build`

`lucidc build` compiles every contract of `lucid.json`, has Clarinet validate them together, and prints the absolute path of the generated `Clarinet.toml` on standard output. It needs Clarinet 4.2.0 on the `PATH` ([download](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0)), or named by `--clarinet PATH` or the `CLARINET` environment variable.

The repository is a project itself: its [lucid.json](../lucid.json) builds the nine example contracts. From the repository root, on Linux x86-64, build the compiler with `cargo build --release --locked` (Rust 1.100 or later), then:

```bash
./target/release/lucidc build
```

To compile, then query the token, in one terminal session:

```bash
manifest=$(./target/release/lucidc build) &&
  clarinet console -m "$manifest" -e '(contract-call? .clarity-coin get-symbol)'
# (ok "CC")
```

The options of `lucidc build`:

- `--manifest /path/to/lucid.json` builds a project from another directory;
- `--clarinet PATH`, or the `CLARINET` environment variable, chooses the Clarinet binary;
- `--deny-warnings` turns warnings into errors ([Warnings](warnings.md#making-warnings-blocking));
- `--message-format json` writes the diagnostics as JSON ([Diagnostics as JSON](#diagnostics-as-json));
- `--check` compares the published Clarity instead of writing it ([below](#checking-the-published-clarity-lucidc-build---check));
- `--epoch 4.1` is accepted and changes nothing: Clarity 7 at epoch 4.1 is the only target of the compiler.

## The manifest: `lucid.json`

The manifest lists the contracts of the project and the settings of its build. The one of the examples:

```json
{
  "lucidc": "0.16.0-dev",
  "epoch": "4.1",
  "out_dir": "examples/clarity",
  "contracts": [
    { "name": "marketplace", "source": "examples/Marketplace.luc" },
    { "name": "asset-reader", "source": "examples/AssetReader.luc" },
    { "name": "clarity-coin", "source": "examples/ClarityCoin.luc" },
    { "name": "collectible", "source": "examples/Collectible.luc" },
    { "name": "token", "source": "examples/Token.luc" },
    { "name": "fallback", "source": "examples/Fallback.luc" }
  ]
}
```

| Field | Content |
|---|---|
| `contracts` | Non-empty list of `name`, `source` pairs. The name is the deployment name, by which other contracts call it; the source is the path of the Lucid file. |
| `dependencies` | Optional list of `name`, `source` pairs for contracts already written in Clarity. A Lucid source is refused there: it belongs to `contracts`. A local name designates a contract of the same deployer. A qualified identifier `ADDRESS.name` keeps the address of a published contract, and requires a `.json` beside the `.clar` ([Dependencies](#dependencies)). |
| `epoch` | The string `"4.1"`, the only accepted value and the default; `"4.0"` is refused. The option `--epoch` takes precedence for the current compilation. |
| `deny_warnings` | Optional boolean, `false` by default. When `true`, a warning fails the build, like the `--deny-warnings` option ([Warnings](warnings.md#making-warnings-blocking)). The spelling `denyWarnings` is refused with the one to write. |
| `allow` | Optional list of warning names (`["unused-private"]`), empty by default. Each one is silenced in every contract of the project, as by an `@allow(name)` before each `contract`, and `deny_warnings` does not block on it. A relayed lint of Clarinet is named `clarinet:<lint>` (`"clarinet:unused_const"`, [Lints of Clarinet](warnings.md#lints-of-clarinet)). An unknown name is an error that gives the close name and the list of warnings; `non-camel-case`, and a lint of Clarinet that Lucid does not relay, get the reason. |
| `out_dir` | Optional folder, relative to the manifest. `lucidc build` also writes each contract there as `<name>.clar`, the Clarity to publish, and `lucidc build --check` compares it ([Build outputs](#build-outputs)). |
| `doc_comments` | Optional, `"none"` by default: what the published Clarity holds of the `///` doc comments. `"summary"` keeps the first paragraph of each declaration that Clarity defines, `"full"` all of it ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)). `lucidc build --check` compiles with it. `lucidc build` refuses `--doc-comments`, which sets the mode of a contract compiled alone. Another value is an error. |
| `lucidc` | Optional exact version of the compiler that builds the project, `"0.15.0"`. Any other version refuses the manifest, so that the published Clarity can be rebuilt byte for byte ([Pinning the compiler](#pinning-the-compiler)). |

Keys are written in snake_case, like those of the generated `Clarinet.toml` and of the `.json` beside a dependency. An unknown key is an error. Relative paths are resolved from the folder of the manifest. Each contract and each dependency is declared once, in any order: Clarinet checks the references between contracts on the whole project, and the manifest of the examples declares Marketplace before Clarity Coin and Collectible, which it calls. Diagnostics give the file, the line and the column, also when an error in a dependency prevents the analysis of another contract.

## Build outputs

A build writes its work into `build/<epoch>/` beside the manifest and, with `out_dir`, the Clarity to publish.

Each successful compilation creates a folder `build/<epoch>/gen-…/`, a generation. It holds the Clarity files, the Clarinet manifest, the simnet settings and the local sources of the traits used. Its Clarinet manifest has a `[linter]` section, so `clarinet check` on it lints the contracts written in Lucid, without the lints that Lucid does not relay ([Lints of Clarinet](warnings.md#lints-of-clarinet)).

The text file `build/<epoch>/CURRENT` holds the name of the active generation. The compiler replaces it atomically once the generation is complete, so a refused compilation keeps the active one.

**Two generations kept.** `build/<epoch>/PREVIOUS` names the generation that was active before the current one. A build that publishes keeps these two and removes the other `gen-…` folders: those of earlier builds, those an earlier version of `lucidc` left, and the folder of a build that stopped before publishing. The path that `lucidc build` prints therefore stays valid until two later builds of the project have published theirs. Nothing else in the folder is touched: a file, a link or a folder whose name is not `gen-` followed by twelve letters or digits stays, and a link is never followed. A generation that cannot be removed (its permissions) stays until a later build removes it, and does not fail the build.

**Simultaneous builds.** Builds validate their contracts in parallel and publish one at a time. From the creation of its generation to the removal of the older ones, a build holds an exclusive lock on the file `build/<epoch>/.lock`, so that no build removes a generation that another is still writing. Two simultaneous compilations each get their own folder, and each prints the path of its own result. Both folders stay, the one published last as the active one and the other as the previous one. The lock goes with the process: a build that stops leaves none behind. A project pins one version of the compiler ([below](#pinning-the-compiler)), so that two versions do not build it at once. `lucidc check` and `lucidc build --check` write no generation and take no lock.

**The files to publish.** The folder `build/` changes name at each build and is not meant to be committed. With `"out_dir"` in the manifest, `lucidc build` also writes each contract of `contracts` there, as `<name>.clar`, once the generation is published: the Clarity to commit and to deploy. `"out_dir": "contracts"` writes into the `contracts/` folder of a Clarinet project ([Deploying on testnet](testnet.md)). A file that already holds those bytes is not rewritten. The dependencies are not written there, and a file of `out_dir` that the manifest does not name is left as it is. A published file that would replace an input of the build is refused. The repository publishes its nine examples in [examples/clarity](../examples/clarity).

## Checking the published Clarity: `lucidc build --check`

`lucidc build --check` fails when a file of `out_dir` is not the Clarity compiled now from its source. It compiles and validates the project as `lucidc build` does, the warnings and `deny_warnings` included, then compares each file of `out_dir` with the Clarity compiled. It writes nothing: no generation, no `CURRENT`, no file of `out_dir`, nothing on standard output. A published file that differs is an error at its first difference, underlined to the end of that line. A missing file is an error without a position. Then comes the count, and the exit status is 1:

```text
<path>/examples/clarity/token.clar:5:38: error: differs from the Clarity compiled from <path>/examples/Token.luc
 5 | (define-constant ZERO_AMOUNT (err u102))
   |                                      ^^^
lucidc: error: 1 published file is not the Clarity compiled now: `lucidc build` rewrites it
```

`lucidc build` names the files by their absolute path, `<path>` being the folder of the manifest. Without `out_dir`, `--check` has nothing to compare and is refused. It is the step of a continuous integration that keeps the committed Clarity equal to its sources ([Annotations in GitHub Actions](#annotations-in-github-actions)). For a single contract, `lucidc FILE.luc -o OUTPUT.clar --check` compares in the same way with `OUTPUT.clar`, without writing it.

### Pinning the compiler

Another version of `lucidc` may write other Clarity for the same sources. Only the compiler decides it: Clarinet validates and lints, it writes nothing. To rebuild the published Clarity byte for byte, a project names the exact version that builds it, `"lucidc": "0.15.0"`. Any other version refuses the manifest before reading a source: `` lucidc: error: <path>/lucid.json: this project pins lucidc 0.14.0, and this is lucidc 0.15.0: another version may produce other Clarity. Build it with lucidc 0.14.0, or change the pin and review the differences with `lucidc build --check` ``.

The value is a version, `MAJOR.MINOR.PATCH` with an optional pre-release; a range (`^0.13`, `~0.13.0`) is refused. A build between two releases is a pre-release, `0.16.0-dev` for the development of 0.16, which no project pinned to a release accepts. `lucidc build` does not ask for a pin. `--check` suggests one when it finds a difference in a project without it, at the end of the count: `` …rewrites it; the manifest pins no compiler: pin this one, `"lucidc": "0.15.0"`, so that the published Clarity can always be rebuilt byte for byte ``.

## Checking the sources without writing: `lucidc check`

`lucidc check` reports what `lucidc build` would report, and writes nothing. It compiles and validates the project as `lucidc build` does, Clarinet included, but writes no generation, no `CURRENT`, no file of `out_dir`, and nothing on standard output. It reads the manifest as `lucidc build` reads it (the pin, `allow`, `deny_warnings`, `doc_comments`, the dependencies). It reports the same errors and warnings with the same exit status, 0 or 1, in the human format or as JSON (`--message-format json`). It compares nothing, and needs no `out_dir`. It takes the options of `lucidc build` (`--manifest`, `--epoch`, `--clarinet`, `--deny-warnings`, `--message-format`) except `--check`.

```bash
lucidc check                                       # the project of lucid.json
lucidc check --manifest app/lucid.json --message-format json
lucidc check Token.luc --dep coin=Coin.luc         # one contract, with the options of lucidc Token.luc
```

`lucidc check INPUT.luc` checks one contract as `lucidc INPUT.luc` compiles it, with the same options (`--contract-name`, `--dep`, `--doc-comments`…) except `-o` and `--check`. It does not write the Clarity, not even on standard output.

`lucidc check` is the command that an editor runs on each save ([Diagnostics as JSON](#diagnostics-as-json)). `lucidc build --check` is the one of a continuous integration, which also compares the published Clarity with the sources. The pair is that of `cargo check` and `cargo fmt --check`: `check` checks the sources, `--check` checks a written output against them.

## Formatting the sources: `lucidc fmt`

`lucidc fmt` lays out the sources of the project, the contracts of `lucid.json` and the files they import, in the one layout of Lucid. `lucidc fmt FILE.luc` formats files. `lucidc fmt --check` writes nothing and fails if a file would change, for continuous integration. Only spaces, line breaks and trailing commas change: the Clarity is the same. The rules and the options are in [Formatting](formatting.md).

## Compiling a single contract

`lucidc FILE.luc` compiles one contract without a manifest, and writes its Clarity once Clarinet has validated it. From the repository root, with the compiler built as [above](#building-a-project-lucidc-build), the examples compile alone this way:

```bash
./target/release/lucidc examples/ClarityCoin.luc --contract-name clarity-coin -o clarity-coin.clar
./target/release/lucidc examples/Collectible.luc --contract-name collectible -o collectible.clar
./target/release/lucidc examples/Marketplace.luc --contract-name marketplace --dep clarity-coin=examples/ClarityCoin.luc --dep collectible=examples/Collectible.luc -o marketplace.clar
./target/release/lucidc examples/AssetReader.luc --contract-name asset-reader -o asset-reader.clar
```

The SIP-010 and SIP-009 traits that these contracts implement need no `--dep`: the compiler ships them ([Dependencies](#dependencies)).

- `-o OUTPUT.clar` (`--output`) writes the Clarity to a file. Without it, the checked Clarity goes to standard output.
- `-o OUTPUT.clar --check` writes nothing and compares the Clarity with `OUTPUT.clar` ([Checking the published Clarity](#checking-the-published-clarity-lucidc-build---check)).
- `--contract-name NAME` sets the deployment name. Without it, the name is that of the `contract` block in kebab-case: `contract ClarityCoin` deploys as `clarity-coin` ([Naming](naming.md)).
- `--dep NAME=FILE` gives a contract that this one calls, and can be repeated ([Dependencies](#dependencies)).
- `--doc-comments summary` or `--doc-comments full` copies the `///` doc comments into the Clarity, as `doc_comments` does in a project ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)).
- `--clarinet PATH` and `CLARINET`, `--deny-warnings` and `--message-format` work as for a project.
- The target is Clarity 7 at epoch 4.1, the only one: `--epoch 4.0` is refused.

`lucidc --help` and `lucidc build --help` list the options; `lucidc --version` prints the version.

## Dependencies

A contract names in its imports the contracts it calls and the traits it uses (`import coin from .clarity_coin;`, `import oracle, { price_source as PriceSource } from .oracle;`), and in `implements` the traits it implements ([Imports](contracts.md#imports)). The names of contracts, traits and methods are resolved against the actual names of the dependencies ([Contracts, traits and external methods](naming.md#contracts-traits-and-external-methods)). A dependency is given by its source:

- for a local contract, `--dep service=contracts/service.clar`;
- for a published contract, `--dep ADDRESS.name=path/name.clar`;
- in a project, the same pairs in the `dependencies` field of `lucid.json`.

The contracts that Clarinet provides and the SIP traits need none (below).

**A dependency written in Lucid.** `--dep NAME=File.luc` compiles `File.luc` with the input, as a contract of the same project deployed under `NAME`. The input is checked against its actual interface, with the types inferred from its bodies, and Clarinet validates both contracts together. Only the input is written, and only its warnings are reported. The Marketplace line above uses it. A Lucid contract is deployed by its project, so `NAME` is a local name; in `lucid.json`, it is a contract of `contracts`:

```text
lucidc: error: --dep SP000000000000000000002Q6VF78.service=Service.luc: a contract written in Lucid is deployed by this project, under a local name (`--dep name=File.luc`); a published contract `ADDRESS.name` is given by its Clarity source (`--dep ADDRESS.name=file.clar`)
lucidc: error: <path>/lucid.json: the dependency `b` is a Lucid source, A.luc: a contract written in Lucid is declared in `contracts`, which compiles it with the project; `dependencies` gives Clarity sources
```

**The version of a Clarity dependency.** The file `name.json` placed beside the `.clar` gives the epoch and the Clarity version of that contract, in the form `{"epoch":"Epoch24","clarity_version":"Clarity2"}`. It is required for a published contract `ADDRESS.name`. For a local contract it is optional: without it, the dependency is analysed as Clarity 7, like the compiled contract; with it, in its original version. A file that is present but malformed is an error.

A Lucid contract can therefore call a contract already deployed in an earlier version of Clarity (BNS-V2 in Clarity 2, tokens, DAOs…): a published contract keeps its version forever. The file also lets it call a contract of the same deployer written in Clarity 1 to 6, whose forms Clarity 7 may no longer have (a Clarity 2 `as-contract`). The corpus port of `zonefile-resolver` compiles this way against the real BNS-V2, a Clarity 2 contract declared `.BNS-V2` ([corpus/deps/bns-v2-real](../corpus/deps/bns-v2-real)).

**The interface beside the source.** The `.json` beside the `.clar` may be the contract's interface, as Clarinet writes it: what a Stacks node answers to `/v2/contracts/interface/ADDRESS/NAME`, or what the Clarinet SDK gives (`getContractsInterfaces`). It holds the epoch and the Clarity version too, and Clarinet accepts its copy as it accepts the metadata alone. A Clarity source does not declare the results of its functions, but the interface does, and the type checker reads them. With `"outputs": {"type": "uint128"}` for `get-x`, `.dep.get_x() + 1` is `(+ (contract-call? .dep get-x) u1)`. Without it, the literal stays an `int`, which Clarinet refuses (`expecting expression of type 'uint', found 'int'`). Its types are shown in Lucid spelling, `amount_ustx` for the field `amount-ustx`. The interface must declare the public and read-only functions of the source, with the same parameters, and only the types that Clarinet writes:

```text
lucidc: error: <path>/dep.json: unknown type `"uint256"` in the result of `get-x`
lucidc: error: <path>/dep.json: this interface does not match the source beside it: the source has a function that the interface lacks, `get-x`
```

A `.json` without `functions` is read for the epoch and the version only.

**The contracts that Clarinet provides**, the boot contracts and the sBTC contracts it embeds, are not declared: the compiler knows them ([The contracts that Clarinet provides](contracts.md#the-contracts-that-clarinet-provides)). Declared, one is refused:

```text
lucidc: error: `SP000000000000000000002Q6VF78.pox-5` is known to the compiler, and Clarinet provides it: remove it from the dependencies
```

**The SIP traits** ship with the compiler, as published on mainnet ([provenance and licence](../src/traits/SOURCES.md)): SIP-009 (`SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait`), SIP-010 (`SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard`) and the two of SIP-013 (`SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait` and `.sip013-transfer-many-trait`). A contract imports them with no dependency. The compiler gives Clarinet the source of each one that a contract of the build or a dependency names, so that Clarinet resolves it without the network, and the compiled contracts keep their identifiers. Declared, one is refused as above: `` `SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait` is known to the compiler, and the compiler gives Clarinet its source: remove it from the dependencies ``.

**Fetching a deployed contract: `lucidc deps add`.** `lucidc deps add ADDRESS.name` fetches a contract from a Stacks node. It writes its source to `deps/ADDRESS.name.clar` beside the manifest and its interface beside it, as `.json`, and adds the contract to the `dependencies` of `lucid.json`, with the height of the block that published it:

```json
{ "name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal", "source": "deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar", "publish_height": 328228 }
```

- The node is that of Hiro on the network of the address, `https://api.hiro.so` for `SP` and `SM`, `https://api.testnet.hiro.so` for `ST` and `SN`, or the one of `--api URL`. It is read by its RPC, `/v2/contracts/source` and `/v2/contracts/interface`.
- Each contract that the source calls, `'ADDRESS.name` or `.name` of its deployer, is fetched with it, except those that the compiler knows and those already in the manifest. Such a contract, which no Lucid source calls, gets its epoch and its version beside it, not its interface. `lucidc deps add SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.esbee-dao-1` fetches the six contracts of the Esbee DAO system.
- `lucid.json` keeps its layout: the entries are written as the others of the manifest are, on their own lines or on the line of the list, and the rest of the file is kept byte for byte.

A contract that the compiler knows, a contract that the node does not have, and a source that does not declare what its interface says are refused, and nothing is written:

```text
lucidc: error: `SP000000000000000000002Q6VF78.pox-5` is known to the compiler, and Clarinet provides it: a source imports it with no dependency
lucidc: error: `SP000000000000000000002Q6VF78.pox-6` is not deployed: https://api.hiro.so does not have it
```

**Checking them: `lucidc deps check`.** `lucidc deps check` fetches the dependencies of the manifest again and compares them with their files: the source byte for byte, the interface or the epoch and version, the height. It writes nothing and fails on a difference (`` deps/….clar: not the source deployed as `…`, from line 12 ``).

These two commands are the only ones that use the network, through `curl`, which must be in the `PATH`, restricted to HTTPS. `lucidc build`, `lucidc check` and the language server read the files, and a missing one names the command that fetches it:

```text
lucidc: error: <path>/deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar: missing; `lucidc deps add SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal` fetches the source and the interface of the deployed contract
```

## How a build is validated

A build checks each contract in stages, in the order of the `origin` table of [Diagnostics as JSON](#diagnostics-as-json): the syntax and the imports of every source, the names and the translation into Clarity, then the types ([What the type checker checks](types.md#what-the-type-checker-checks)). The warnings of Lucid are computed after the type checker. Clarinet then analyses the generated contract with its dependencies, and checks, on an instrumented copy, the annotations that the syntax of Clarity does not keep. Its lints of the contract are relayed as warnings `clarinet:<lint>` ([Lints of Clarinet](warnings.md#lints-of-clarinet)). The compiler replaces the output file only after validation.

Forms without a dedicated Lucid syntax remain reachable through native `clarity` blocks or qualified intrinsics (`clarity::`), as the registry allows. The [specification](../SPEC.md) describes the core of the language; the pages of this guide describe each area in detail ([documentation index](README.md)).

## Error messages

The compiler writes its diagnostics to standard error, in the format of gcc and clang. An error found in a source gives the file, the line and the column, then `error:` and the message. Then comes the line of the source, with what the error is about underlined: a name, an expression, or the token where it starts. A warning has the same form, with `warning[name]:` instead of `error:` ([Warnings](warnings.md)):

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

When Clarinet refuses the generated contract, the error stands at the Lucid source that produced the faulty Clarity, and its message, which is Clarinet's, starts with `generated contract:`. An error in a Clarity dependency stands at its position in the `.clar` file. The reproduction `05` of the corpus gives:

<!-- lucid program 05-exported-name-in-block.luc
@abi(kebab)
contract Repro {
    readonly fn is_good(a: uint): bool { return a > 0u; }
    readonly fn f(a: List<uint, 4>): List<bool, 4> {
        return clarity<List<bool, 4>> { (map is_good a) };
    }
}
-->
```text
05-exported-name-in-block.luc:5:41: error: generated contract: use of illegal / unresolved function 'is_good
 5 |         return clarity<List<bool, 4>> { (map is_good a) };
   |                                         ^^^^^^^^^^^^^^^
```

**A syntax error does not hide the rest of its file.** After an error in a declaration of a contract or of a module, the parser resumes at the next line that starts a declaration (`public`, `readonly`, `private`, `state`, `map`, `const`, `struct`, `type`, `trait`, `fungible`, `nonfungible`, `clarity`, or an attribute `@`), or at the brace that closes the contract. It reports the errors of the declarations that follow:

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

The first error is the one the parser would report alone, and no two errors stand at one position. A lexical error (an unterminated string or comment, a character that Lucid does not use) ends the reading of its file, whose text after it is not reliable. Since the parser resumes at the start of a line, a declaration written on the line of an error is not read again.

In a build, each source is read even when another one fails. `lucidc build`, `lucidc check` and `lucidc FILE.luc --dep NAME=File.luc` report the errors of the syntax and of the imports of every contract, and those of a module that several contracts import once. The stages after the imports run when every source has been read.

**Warnings after errors.** When a compilation fails, the warnings of Lucid follow its errors. They are computed whatever the errors, except `deep-nesting`, which needs the Clarity that a refused lowering does not produce. `--deny-warnings` adds no refusal to a compilation that an error refuses already. A type error is held back while the lowering of the same contract fails: a type error on a misread program would mislead.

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

An error that has no position in a source (the command line, the manifest, a file that cannot be read, the Clarinet binary, the refusal of `--deny-warnings`) starts with the name of the compiler. Its message starts with the path of the file concerned, if there is one, and `lucidc build` names the manifest by its absolute path:

```text
lucidc: error: unknown option `--output-dir`
lucidc: error: Missing.luc: No such file or directory (os error 2)
lucidc: error: <path>/lucid.json: `denyWarnings` is written `deny_warnings` since 0.11
```

### Diagnostics as JSON

`--message-format json` writes each diagnostic as one JSON object per line (JSON Lines), for an editor, a language server or a script. It works on `lucidc FILE.luc`, `lucidc build` and `lucidc check`. The diagnostics go to standard error, as in the human format, which `--message-format human` gives and which stays the default. Standard output keeps the Clarity, or the path of the `Clarinet.toml` of a build, and the exit status does not change: 0, or 1 when the compilation fails. The option is read before the other arguments, so that an error of the command line is written in JSON too; an unknown format is refused in the human format. The type error above gives:

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    readonly fn balance(who: principal): uint {
        return balances[who];
    }
}
-->
```json
{"schema":1,"type":"diagnostic","severity":"error","name":null,"origin":"types","message":"return type: `balance` is declared to return uint, but this value is of type uint?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`","file":"Vault.luc","range":{"start":{"line":5,"column":16,"offset":121},"end":{"line":5,"column":29,"offset":134}},"suggestions":[],"related":[],"rendered":"Vault.luc:5:16: error: return type: `balance` is declared to return uint, but this value is of type uint?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`\n 5 |         return balances[who];\n   |                ^^^^^^^^^^^^^"}
```

| Field | Content |
|---|---|
| `schema` | `1`, the version of this schema. It changes only if a field changes its meaning or disappears; a field may be added without changing it, so a reader ignores the fields it does not know |
| `type` | `"diagnostic"` |
| `severity` | `"error"` or `"warning"` |
| `name` | The stable name of a warning (`"unwrap-panic"`, `"clarinet:unused_const"`), the one that `@allow` takes; `null` for an error |
| `origin` | The stage of `lucidc` that produced the diagnostic, one of the eleven below; the human format does not show it |
| `message` | The message, as the human format writes it after `error: ` or `warning[name]: ` |
| `file` | The path of the file, as the human format writes it; `null` for an error without a position in a source |
| `range` | `start` and `end`, each with `line` and `column` counted from 1, the column in characters, and `offset`, in bytes of the UTF-8 file from 0; `end` is excluded. A range covers what the diagnostic is about (a name, an expression), or at least the token where it starts; it is empty only at the end of a file. `null` without a position |
| `suggestions` | Edits that fix the diagnostic, each with a `message`, the `range` to replace and its `replacement`: the name to write, for an error of names when one declaration is close to the name written; `[]` otherwise |
| `related` | Other places that the diagnostic names, each with a `message`, a `file` and a `range`: the declaration that an error of names suggests, or of which it says that the name written repeats it otherwise; `[]` otherwise |
| `rendered` | The diagnostic in the human format, excerpt included |

A name that names nothing gets the one declaration close to it, when there is one, as one suggestion, never a list: the same name but for its case and its separators, or else one at two edits at most (a third of the name when it is longer). There is none when two names are as close:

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

A name called, `helpr(1)`, gets the function close to it in the same way, or the function of the standard library that it misspells, `print` for `prnt`, which no declaration holds.

An error without a position has neither file nor range:

```json
{"schema":1,"type":"diagnostic","severity":"error","name":null,"origin":"cli","message":"Missing.luc: No such file or directory (os error 2)","file":null,"range":null,"suggestions":[],"related":[],"rendered":"lucidc: error: Missing.luc: No such file or directory (os error 2)"}
```

`origin` tells an error of a source from one of the command line or of the manifest, and a refusal of the type checker from one of the syntax, of the names or of the lowering:

| `origin` | What produced the diagnostic |
|---|---|
| `"cli"` | The command line: an unknown option, a missing value, no input file, the deployment name, a dependency of `--dep`, a file it names that cannot be read or written |
| `"project"` | The manifest, `lucid.json`: its JSON and its fields, the pin of the compiler, the contracts and the dependencies it lists, the files it names |
| `"syntax"` | The lexer and the parser: a form that does not parse, a name that breaks the [naming rule](naming.md) where it is declared or read |
| `"imports"` | The files that a source imports: a file that cannot be found or read, an imported name, the structs, type aliases and constants it shares; a file without `contract` compiled alone |
| `"names"` | The names: a name that names nothing in scope (a value, a function, a type, a trait, a contract), or that is not written as its declaration; with the declaration close to it, if there is one, in `suggestions` and `related`. Found while translating into Clarity |
| `"lowering"` | The translation into Clarity: a form refused, the depth of the Clarity produced, a doc comment that cannot be published |
| `"types"` | The type checker, the effects of `readonly` functions included |
| `"lint"` | The warnings of Lucid, and the refusal of `--deny-warnings` |
| `"clarinet"` | Clarinet: an error in the generated contract or in a Clarity dependency, a relayed lint (`clarinet:<lint>`), a failure to run it (its binary, its version) |
| `"check"` | `--check` of `lucidc`, `lucidc build` and `lucidc fmt`: a file that is not what `lucidc` would write, and their count |
| `"format"` | A fault of the formatter, which leaves the file as it is |

A compilation stops at the first stage that refuses it, in the order of the table, the syntax and the imports of all its sources together. The names and the lowering report their errors before the type checker, since a type error on a misread program would mislead. So a contract refused for its form has errors of `syntax`, `imports`, `names` or `lowering`, and none of `types`; the [mutation trials](verification.md#mutations) read this to tell the two kinds of refusal apart. Each contract of a build goes through these stages, whatever the others give.

The diagnostics come in the order of the human format. The warnings of Lucid (`lint`) come once Clarinet has validated the contracts, or after the errors of a refused build ([Warnings after errors](#error-messages)); those of Clarinet (`clarinet`) once it has validated the contracts. Under `--deny-warnings`, the warnings keep their severity, followed by the refusal, an error without a position. The error of a Clarity dependency has the range that Clarinet gives in its `.clar` file. An error that Clarinet finds in the generated contract has the range of the Lucid source that produced the faulty Clarity (the expression, the text of a `clarity` block), or of the token where it starts.

### Annotations in GitHub Actions

The first line of a diagnostic, `file:line:column: error: message` or `warning[name]:`, keeps this form so that a problem matcher can read it. [.github/lucidc-problem-matcher.json](../.github/lucidc-problem-matcher.json) turns each diagnostic of a step into an annotation of the run, at its file and line, with the name of a warning as its code. Register it around the steps that build the project, not around those that print refused programs on purpose. The continuous integration of Lucid registers it around `lucidc build --check` of the examples only, since its test suites print such programs:

```yaml
- name: Examples, diagnostics as annotations
  run: |
    echo "::add-matcher::.github/lucidc-problem-matcher.json"
    code=0
    target/release/lucidc build --check --deny-warnings || code=$?
    echo "::remove-matcher owner=lucidc::"
    echo "::remove-matcher owner=lucidc-global::"
    exit "$code"
```

GitHub shows at most 10 error and 10 warning annotations per step, and 50 per job; the log of the step keeps every diagnostic.
