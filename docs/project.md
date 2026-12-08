# Building a project: `lucid.json`, outputs and dependencies

## Starting a project: `lucidc new`

`lucidc new NAME` writes a project to start from into the folder `NAME`, which must be new or empty, and `lucidc build` compiles it:

```bash
lucidc new mytoken
cd mytoken && lucidc build
```

The project holds `lucid.json`, pinned to the compiler that wrote it, with `"out_dir": "contracts"` and `"deny_warnings": true`; its Lucid sources in `src/`; a `.gitignore` that leaves out `build/`; and a short README. `--template` chooses the sources, which are examples of the compiler and compile to the Clarity of [examples/clarity](../examples/clarity):

| Template | Contracts |
|---|---|
| `token`, the default | `clarity-coin`, a SIP-010 fungible token |
| `nft` | `collectible`, a SIP-009 NFT that its holder can list for sale |
| `marketplace` | `marketplace`, which sells `collectible` for `clarity-coin`, with both |
| `dao` | `dao`, which runs proposals as itself; `council`, an extension whose members submit them; `bootstrap`, its first proposal |

The default is the token: one contract, the most common first one, which the marketplace builds on. Deploying is Clarinet's job: `clarinet new .` in the folder makes it a Clarinet project as well, whose `Clarinet.toml` then lists each file of `contracts/` ([Deploying on testnet](testnet.md)).

## Building the nine example contracts

From the repository root, on Linux x86-64, install Clarinet 4.2.0 and put it on the `PATH`. Build the compiler with `cargo build --release --locked` (Rust 1.100 or later). [Download Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0)

```bash
./target/release/lucidc build
```

The command reads [lucid.json](../lucid.json) and writes the absolute path of the generated `Clarinet.toml` to standard output. To compile, then query the token, in one terminal session:

```bash
manifest=$(./target/release/lucidc build) &&
  clarinet console -m "$manifest" -e '(contract-call? .clarity-coin get-symbol)'
# (ok "CC")
```

The project targets Clarity 7 at epoch 4.1, the only target of the compiler; `--epoch 4.1` is accepted and changes nothing. `--manifest /path/to/lucid.json` runs the compiler from another directory. `--clarinet PATH` and the `CLARINET` environment variable choose the Clarinet binary. `--deny-warnings` turns warnings into errors (see [Warnings](warnings.md)).

## The manifest: `lucid.json`

The manifest of the examples:

```json
{
  "lucidc": "0.15.0-dev",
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
| `contracts` | Non-empty list of `name`, `source` pairs. The name is used for inter-contract calls; the source is the path of the Lucid file. |
| `dependencies` | Optional list of `name`, `source` pairs for Clarity contracts already written; a Lucid source is refused there, it belongs to `contracts`. A local name designates a contract of the same deployer. A qualified identifier keeps the address of the published contract and requires a `.json` metadata file beside the `.clar`. For a local name this file is optional: when present, it gives the epoch and Clarity version of an already deployed contract; when absent, the dependency is analysed as Clarity 7. |
| `epoch` | The string `"4.1"`, the only accepted value and the default. `"4.0"` is refused since v0.8. The command-line option `--epoch` takes precedence for the current compilation. |
| `deny_warnings` | Optional boolean, `false` by default. When `true`, a warning fails the build, like the `--deny-warnings` option (see [Warnings](warnings.md)). Until v0.10 the key was written `denyWarnings`; since 0.11 that key is refused: `` lucidc: error: <path>/lucid.json: `denyWarnings` is written `deny_warnings` since 0.11 ``. |
| `allow` | Optional list of warning names (`["unused-private"]`), empty by default. Each one is silenced in every contract of the project, as by an `@allow(name)` before each `contract`, and `deny_warnings` does not block on it. A relayed lint of Clarinet is named `clarinet:<lint>` (`"clarinet:unused_const"`, v0.12, see [Lints of Clarinet](warnings.md#lints-of-clarinet)). An unknown name is a manifest error that gives the close name and the list of warnings; `non-camel-case`, removed in 0.11, gives the reason, as does a lint of Clarinet that Lucid does not relay. |
| `out_dir` | Optional folder, relative to the manifest (v0.13): `lucidc build` also writes each contract there as `<name>.clar`, the Clarity to publish, and `lucidc build --check` compares it ([Build outputs](#build-outputs)). |
| `doc_comments` | Optional, `"none"` by default (v0.13): what the published Clarity holds of the `///` doc comments, nothing, `"summary"` (the first paragraph of each declaration that Clarity defines) or `"full"` ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)). `lucidc build --check` compiles with it; `lucidc build` refuses `--doc-comments`, which sets the mode of a contract compiled alone. Another value is a manifest error. |
| `lucidc` | Optional exact version of the compiler that builds the project, `"0.14.0"` (v0.13): any other version refuses the manifest, so that the published Clarity can be rebuilt byte for byte ([The compiler pinned](#checking-the-published-clarity-lucidc-build---check)). |

Keys are written in snake_case, like those of the generated `Clarinet.toml` and of the adjacent `.json` of a dependency; an unknown key is an error. Relative paths are resolved from the manifest's folder. Each contract and each dependency is declared once. Clarinet checks the references between contracts on the complete project; the supplied manifest declares Marketplace before Clarity Coin and Collectible. Lucid diagnostics give the file, the line and the column, including when an error in a dependency prevents the analysis of another contract.

## Build outputs

Each successful compilation creates a folder `build/<epoch>/gen-…/` next to the manifest. It contains the Clarity files, the Clarinet manifest, the simnet settings and the local sources of the traits used. The temporary annotation checks stay in the compiler's validation directory. Since v0.12, the Clarinet manifest has a `[linter]` section: `clarinet check` on it lints the contracts written in Lucid, without the lints that Lucid does not relay ([Lints of Clarinet](warnings.md#lints-of-clarinet)).

The text file `build/<epoch>/CURRENT` holds the name of the active folder. The compiler replaces it atomically once the generation is complete. A refused compilation keeps the active version.

**Two generations kept** (v0.14). `build/<epoch>/PREVIOUS` names the generation that was active before the current one; a build that publishes keeps these two and removes the other `gen-…` folders: the generations of earlier builds, those an earlier version of `lucidc` left included, and the folder of a build that stopped before publishing it. The path that `lucidc build` prints therefore stays valid until two later builds of the project have published theirs. Until v0.13, every generation was kept. Nothing else in the folder is touched: a file, a link or a folder that `lucidc` does not name `gen-` followed by twelve letters or digits stays, and a link is never followed. A generation that cannot be removed (its permissions) stays until a later build removes it, as a temporary folder would, and does not fail the build.

Builds validate their contracts in parallel and publish one at a time: from the creation of its generation to the removal of the older ones, a build holds an exclusive lock on the file `build/<epoch>/.lock`, so that no build removes a generation that another is still writing. Two simultaneous compilations each get their own folder, each returns the path of its own result, and both folders stay, the one published last as the active one and the other as the previous one. The lock goes with the process: a build that stops leaves none behind. A build of `lucidc` 0.13 or earlier does not take it; a project pins one version of the compiler (below), so that two versions do not build it at once. `lucidc check` and `lucidc build --check` write no generation and take no lock.

**The files to publish** (v0.13). The folder `build/` changes name at each build and is not meant to be committed. With `"out_dir"` in the manifest, `lucidc build` also writes each contract of `contracts` there, as `<name>.clar`, once the generation is published: the Clarity to commit and to deploy (`"out_dir": "contracts"` writes into the `contracts/` folder of a Clarinet project; [Deploying on testnet](testnet.md)). A file whose bytes are already those is not rewritten; the dependencies are not written there, and a file of `out_dir` that the manifest does not name is left as it is. A published file that would replace an input of the build is refused. The repository publishes its nine examples in [examples/clarity](../examples/clarity).

## Checking the published Clarity: `lucidc build --check`

`lucidc build --check` (v0.13) compiles and validates the project as `lucidc build` does, the warnings and `deny_warnings` included, then compares each file of `out_dir` with the Clarity compiled now. It writes nothing: no generation, no `CURRENT`, no file of `out_dir`, nothing on standard output. A published file that differs is an error at its first difference, underlined to the end of that line; a missing file, an error without a position; then the count, and the exit status is 1:

```text
<path>/examples/clarity/token.clar:5:38: error: differs from the Clarity compiled from <path>/examples/Token.luc
 5 | (define-constant ZERO_AMOUNT (err u102))
   |                                      ^^^
lucidc: error: 1 published file is not the Clarity compiled now: `lucidc build` rewrites it
```

`lucidc build` names the files by their absolute path, `<path>` being the folder of the manifest. Without `out_dir`, `--check` has nothing to compare and is refused. It is the step of a continuous integration that keeps the committed Clarity equal to its sources; the one of Lucid runs it on the examples ([Annotations in GitHub Actions](#annotations-in-github-actions)). For a single contract, `lucidc FILE.luc -o OUTPUT.clar --check` compares in the same way with `OUTPUT.clar`, without writing it.

**The compiler pinned.** Another version of `lucidc` may write other Clarity for the same sources (0.13 rewrites the Clarity of 0.12, 0.14 two of its forms, and the patch release 0.10.1 changed it too), and only the compiler decides it: Clarinet validates and lints, it writes nothing. To rebuild the published Clarity byte for byte, a project names the exact version that builds it, `"lucidc": "0.14.0"`: any other version refuses the manifest before reading a source, `` lucidc: error: <path>/lucid.json: this project pins lucidc 0.13.0, and this is lucidc 0.14.0: another version may produce other Clarity. Build it with lucidc 0.13.0, or change the pin and review the differences with `lucidc build --check` ``. The value is a version, `MAJOR.MINOR.PATCH` with an optional pre-release; a range (`^0.13`, `~0.13.0`) is refused. A build between two releases is a pre-release, `0.15.0-dev` for the development of 0.15, which no project pinned to a release accepts. `lucidc build` does not ask for a pin; `--check` suggests one when it finds a difference in a project without it, at the end of the count: `` …rewrites it; the manifest pins no compiler: pin this one, `"lucidc": "0.14.0"`, so that the published Clarity can always be rebuilt byte for byte ``. The manifest of the examples pins the version under development, 0.15.0-dev, until the release of 0.15.0.

## Checking the sources without writing: `lucidc check`

`lucidc check` (v0.14) compiles and validates the project as `lucidc build` does, Clarinet included, and writes nothing: no generation, no `CURRENT`, no file of `out_dir`, nothing on standard output. It reads the manifest as `lucidc build` reads it (the pin, `allow`, `deny_warnings`, `doc_comments`, the dependencies), and reports the same errors and warnings with the same exit status, 0 or 1, in the human format or as JSON (`--message-format json`). It compares nothing, and needs no `out_dir`. It takes the options of `lucidc build` (`--manifest`, `--epoch`, `--clarinet`, `--deny-warnings`, `--message-format`), but `--check`.

```bash
lucidc check                                       # the project of lucid.json
lucidc check --manifest app/lucid.json --message-format json
lucidc check Token.luc --dep coin=Coin.luc         # one contract, with the options of lucidc Token.luc
```

`lucidc check INPUT.luc` checks one contract as `lucidc INPUT.luc` compiles it, with the same options (`--contract-name`, `--dep`, `--doc-comments`…), but `-o` and `--check`: it does not write the Clarity, not even on standard output. It is the command that an editor runs on each save ([Diagnostics as JSON](#diagnostics-as-json)); `lucidc build --check` is the one of a continuous integration, which also compares the published Clarity with the sources. The pair is that of `cargo check` and `cargo fmt --check`: `check` checks the sources, `--check` checks a written output against them.

## Formatting the sources: `lucidc fmt`

`lucidc fmt` lays out the sources of the project, the contracts of `lucid.json` and the files they import, in the one layout of Lucid; `lucidc fmt FILE.luc` formats files, and `lucidc fmt --check` writes nothing and fails if a file would change, for continuous integration. Only spaces, line breaks and trailing commas change: the Clarity is the same. The rules and the options are in [Formatting](formatting.md).

## Compiling a single contract

On Linux x86-64, install Clarinet 4.2.0 and put it on the `PATH`. First build the compiler with `cargo build --release --locked`; it is produced in `target/release/lucidc`. Then run the following commands from the repository root. [Download Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0)

```bash
./target/release/lucidc examples/ClarityCoin.luc --contract-name clarity-coin -o clarity-coin.clar
./target/release/lucidc examples/Collectible.luc --contract-name collectible -o collectible.clar
./target/release/lucidc examples/Marketplace.luc --contract-name marketplace --dep clarity-coin=examples/ClarityCoin.luc --dep collectible=examples/Collectible.luc -o marketplace.clar
./target/release/lucidc examples/AssetReader.luc --contract-name asset-reader -o asset-reader.clar
```

The SIP-010 and SIP-009 traits that these contracts implement need no `--dep`: the compiler ships them ([below](#dependencies)).

The target is Clarity 7 at epoch 4.1, the only one (`--epoch 4.0` is refused since v0.8). To use a Clarinet binary from another location, set `CLARINET` or pass `--clarinet PATH`. Without `-o` (`--output`), the compiler writes the checked Clarity to standard output; with `-o OUTPUT.clar --check`, it writes nothing and compares the Clarity with `OUTPUT.clar` ([Checking the published Clarity](#checking-the-published-clarity-lucidc-build---check)). Without `--contract-name`, the deployment name is the name of the `contract` block converted to kebab-case: `contract ClarityCoin` deploys as `clarity-coin` (see [Naming](naming.md)). `--dep` can be repeated. `--doc-comments summary` or `--doc-comments full` copies the `///` doc comments into the Clarity, as `doc_comments` does in a project ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)). `lucidc --help` and `lucidc build --help` list the options; `lucidc --version` prints the version.

## Dependencies

The imports of a contract name the contracts it calls and the traits it uses (`import coin from .clarity_coin;`, `import oracle, { price_source as PriceSource } from .oracle;`), and `implements` the traits it implements ([Imports](contracts.md#imports)). The names of contracts, traits and methods are resolved against the actual names of the dependencies (see [Contracts, traits and external methods](naming.md#contracts-traits-and-external-methods)). For a local contract, pass for example `--dep service=contracts/service.clar`. For a published contract, pass `--dep ADDRESS.name=path/name.clar`. In a project, the same pairs go in the `dependencies` field of `lucid.json`.

**A dependency written in Lucid** (v0.12). `--dep NAME=File.luc` compiles `File.luc` with the input, as a contract of the same project deployed under `NAME`: the input is checked against its actual interface, with the types inferred from its bodies, and Clarinet validates both contracts together; only the input is written, and only its warnings are reported. The Marketplace line above uses it. A Lucid contract is deployed by its project, so NAME is a local name; in `lucid.json`, it is a contract of `contracts`:

```text
lucidc: error: --dep SP000000000000000000002Q6VF78.service=Service.luc: a contract written in Lucid is deployed by this project, under a local name (`--dep name=File.luc`); a published contract `ADDRESS.name` is given by its Clarity source (`--dep ADDRESS.name=file.clar`)
lucidc: error: <path>/lucid.json: the dependency `b` is a Lucid source, A.luc: a contract written in Lucid is declared in `contracts`, which compiles it with the project; `dependencies` gives Clarity sources
```

Until v0.11, a `.luc` given to `--dep` was read as Clarity, with an empty interface: no call to it was resolved (`` `get_balance` becomes `get-balance`, absent from the public and readonly functions of `.coin`; no such name is known here ``).

The file `name.json` placed beside the `.clar` gives the epoch and the Clarity version of that contract, in the form `{"epoch":"Epoch24","clarity_version":"Clarity2"}`. It is required for a published contract. For a local contract it is optional: without it, the dependency is analysed as Clarity 7, like the compiled contract; with it, the dependency is analysed in its original version, which allows calling a contract of the same deployer written in Clarity 1 to 6 (a Clarity 2 `as-contract` no longer exists in Clarity 7). A file that is present but malformed is an error.

A Lucid contract can therefore call a contract already deployed in an earlier version of Clarity (BNS-V2 in Clarity 2, tokens, DAOs…): a published contract keeps its version forever. The adjacent `.json` was already required for a qualified dependency `ADDRESS.name`; since v0.8 it is also read, when it exists, for a local dependency (`.BNS-V2`, a contract of the same deployer). The corpus port of `zonefile-resolver` compiles this way against the real BNS-V2, a Clarity 2 contract declared `.BNS-V2` ([corpus/deps/bns-v2-real](../corpus/deps/bns-v2-real)).

**The interface beside the source** (v0.15). The `.json` beside the `.clar` may be the contract's interface, as Clarinet writes it: what a Stacks node answers to `/v2/contracts/interface/ADDRESS/NAME`, or what the Clarinet SDK gives (`getContractsInterfaces`). It holds the epoch and the Clarity version too, and Clarinet accepts its copy as it accepts the metadata alone. A Clarity source does not declare the results of its functions; the interface does, and the type checker reads them: with `"outputs": {"type": "uint128"}` for `get-x`, `.dep.get_x() + 1` is `(+ (contract-call? .dep get-x) u1)`, where without it the literal stays an `int`, which Clarinet refuses (`expecting expression of type 'uint', found 'int'`). Its types are shown in Lucid spelling, `amount_ustx` for the field `amount-ustx`. The interface must declare the public and read-only functions of the source, with the same parameters, and only the types that Clarinet writes:

```text
lucidc: error: <path>/dep.json: unknown type `"uint256"` in the result of `get-x`
lucidc: error: <path>/dep.json: this interface does not match the source beside it: the source has a function that the interface lacks, `get-x`
```

A `.json` without `functions` is read as before, for the epoch and the version only.

**The contracts that Clarinet provides** (v0.15), the boot contracts and the sBTC contracts it embeds, are not declared: the compiler knows them ([The contracts that Clarinet provides](contracts.md#the-contracts-that-clarinet-provides)). Declared, one is refused:

```text
lucidc: error: `SP000000000000000000002Q6VF78.pox-5` is known to the compiler, and Clarinet provides it: remove it from the dependencies
```

**The SIP traits** (v0.15), SIP-009 (`SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait`), SIP-010 (`SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard`) and the two of SIP-013 (`SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait` and `.sip013-transfer-many-trait`), ship with the compiler, as published on mainnet ([provenance and licence](../src/traits/SOURCES.md)): a contract imports them with no dependency, and the compiler gives Clarinet the source of each one that a contract of the build or a dependency names, in the cache of the generation, so that Clarinet resolves it without the network. The compiled contracts keep their identifiers. Declared, one is refused as above, `` `SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait` is known to the compiler, and the compiler gives Clarinet its source: remove it from the dependencies ``. Until v0.15, the examples declared copies of the first two, in `examples/standards/`.

**Fetching a deployed contract: `lucidc deps add`** (v0.15). `lucidc deps add ADDRESS.name` fetches a contract from a Stacks node, by its RPC (`/v2/contracts/source` and `/v2/contracts/interface`): its source, written to `deps/ADDRESS.name.clar` beside the manifest, and its interface, written beside it as `.json`; it adds the contract to the `dependencies` of `lucid.json`, with the height of the block that published it:

```json
{ "name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal", "source": "deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar", "publish_height": 328228 }
```

The node is that of Hiro on the network of the address, `https://api.hiro.so` for `SP` and `SM`, `https://api.testnet.hiro.so` for `ST` and `SN`, or the one of `--api URL`. Each contract that the source calls, `'ADDRESS.name` or `.name` of its deployer, is fetched with it, but those that the compiler knows and those already in the manifest; such a contract, which no Lucid source calls, gets its epoch and its version beside it, not its interface. `lucidc deps add SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.esbee-dao-1` fetches the six contracts of the Esbee DAO system in about 5 seconds, `sbtc-withdrawal` alone in under one. The entries are added as the others of the manifest are written, on their lines or on the line of the list, and the rest of the file is kept byte for byte. A contract that the compiler knows, a contract that the node does not have, and a source that does not declare what its interface says are refused, and nothing is written:

```text
lucidc: error: `SP000000000000000000002Q6VF78.pox-5` is known to the compiler, and Clarinet provides it: a source imports it with no dependency
lucidc: error: `SP000000000000000000002Q6VF78.pox-6` is not deployed: https://api.hiro.so does not have it
```

`lucidc deps check` fetches the dependencies of the manifest again and compares them with their files, the source byte for byte, the interface or the epoch and version, the height; it writes nothing and fails on a difference (`` deps/….clar: not the source deployed as `…`, from line 12 ``). These two commands are the only ones that use the network, through `curl`, which must be in the `PATH`, restricted to HTTPS; `lucidc build`, `lucidc check` and the language server read the files, and a missing one names the command that fetches it:

```text
lucidc: error: <path>/deps/SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal.clar: missing; `lucidc deps add SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal` fetches the source and the interface of the deployed contract
```

## How a build is validated

The parser builds the Lucid AST and the generator produces the Clarity with its source map, which gives the Lucid source of each form of the Clarity (since v0.13, its range); the diagnostics of Clarinet are placed with it. The type checker checks types on the AST (see [Type checking](types.md#type-checking)), then the warnings are computed. Clarinet then analyses the contract and checks, on an instrumented copy, the annotations that the Clarity syntax does not keep; its lints of the contract, configured in the `[linter]` section of the project it checks, are relayed as warnings `clarinet:<lint>` (v0.12, [Lints of Clarinet](warnings.md#lints-of-clarinet)). The compiler replaces the output file only after validation. Forms without a dedicated Lucid syntax remain reachable through native `clarity` blocks or qualified intrinsics (`clarity::`), as the registry allows. The [specification](../SPEC.md) describes the core of the language; the pages of this guide describe each area in detail ([documentation index](README.md)).

## Error messages

The compiler writes its diagnostics to standard error, in the format of gcc and clang. An error found in a source gives the file, the line and the column, then `error:` and the message, then the line of the source, with what the error is about underlined (a name, an expression, or the token where it starts); a warning has the same form, introduced by `warning[name]:` instead of `error:` (see [Warnings](warnings.md)):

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

When Clarinet refuses the generated contract, the error is reported at the position of the Lucid source that produced the faulty Clarity, and the message, which is Clarinet's, starts with `generated contract:`; an error in a Clarity dependency is reported at its position in the `.clar` file. The reproduction `05` of the corpus gives:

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

A syntax error does not hide the rest of its file (v0.14). After an error in a declaration of a contract or of a module, the parser resumes at the next line that starts a declaration (`public`, `readonly`, `private`, `state`, `map`, `const`, `struct`, `type`, `interface`, `fungible`, `nonfungible`, `clarity`, or an attribute `@`), or at the brace that closes the contract, and reports the errors of the declarations that follow:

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

The first error is the one the parser reports alone, as before v0.14, and no two errors stand at one position. A lexical error (an unterminated string or comment, a character that Lucid does not use) ends the reading of its file, whose text after it is not reliable; and since the parser resumes at the start of a line, a declaration written on the line of an error is not read again. In a build, each source is read even when another one fails: `lucidc build`, `lucidc check` and `lucidc FILE.luc --dep NAME=File.luc` report the errors of the syntax and of the imports of every contract, and those of a module that several contracts import once; the stages after the imports run when every source has been read.

When a compilation fails, the warnings of Lucid follow its errors (v0.14): they are computed whatever the errors, but `deep-nesting`, which needs the Clarity of a contract that the lowering refused, and `--deny-warnings` adds no refusal to a compilation that an error refuses already. A type error is held back while the lowering of the same contract fails: a type error on a misread program would mislead.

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

An error that has no position in a source (the command line, the manifest, a file that cannot be read, the Clarinet binary, the refusal of `--deny-warnings`) starts with the name of the compiler; its message starts with the path of the file concerned, if there is one, and `lucidc build` names the manifest by its absolute path:

```text
lucidc: error: unknown option `--output-dir`
lucidc: error: Missing.luc: No such file or directory (os error 2)
lucidc: error: <path>/lucid.json: `denyWarnings` is written `deny_warnings` since 0.11
```

Until v0.12, an error was written without `error:` (`Vault.luc:5:16: return type: …`), and an error without a position without `lucidc: error:`; until v0.13, only type errors and warnings showed the line of the source.

### Diagnostics as JSON

`--message-format json`, on `lucidc FILE.luc` as on `lucidc build` (v0.13) and `lucidc check` (v0.14), writes each diagnostic as one JSON object per line (JSON Lines), for an editor, a language server or a script. They go to standard error, as in the human format, which `--message-format human` gives and which stays the default: standard output keeps the Clarity, or the path of the `Clarinet.toml` of a build, and the exit status does not change (0, or 1 when the compilation fails). The option is read before the other arguments, so that an error of the command line is written in JSON too; an unknown format is refused in the human format. The type error above gives:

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
| `origin` | The stage of `lucidc` that produced the diagnostic (v0.13), one of the eleven below; the human format does not show it |
| `message` | The message, as the human format writes it after `error: ` or `warning[name]: ` |
| `file` | The path of the file, as the human format writes it; `null` for an error without a position in a source |
| `range` | `start` and `end`, each with `line` and `column` counted from 1, the column in characters, and `offset`, in bytes of the UTF-8 file from 0; `end` is excluded. A range covers what the diagnostic is about (a name, an expression), or at least the token where it starts; it is empty only at the end of a file. `null` without a position |
| `suggestions` | Edits that fix the diagnostic (v0.14), each with a `message`, the `range` to replace and its `replacement`: the name to write, for an error of names when one declaration is close to the name written; `[]` otherwise |
| `related` | Other places that the diagnostic names (v0.14), each with a `message`, a `file` and a `range`: the declaration that an error of names suggests, or of which it says that the name written repeats it otherwise; `[]` otherwise |
| `rendered` | The diagnostic in the human format, excerpt included |

A name that names nothing gets the one declaration close to it, when there is one: the same name but for its case and its separators, or else one at two edits at most (a third of the name when it is longer), as one suggestion, never a list, nothing when two names are as close (v0.14):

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

A name called, `helpr(1)`, gets the function close to it in the same way, or the function of the standard library that it misspells, `print` for `prnt`, which no declaration holds (v0.15).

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
| `"names"` | The names (v0.14): a name that names nothing in scope (a value, a function, a type, a trait, a contract), or that is not written as its declaration; with the declaration close to it, if there is one, in `suggestions` and `related`. Found while translating into Clarity |
| `"lowering"` | The translation into Clarity: a form refused, the depth of the Clarity produced, a doc comment that cannot be published (a name that names nothing, until v0.14) |
| `"types"` | The type checker, the effects of `readonly` functions included |
| `"lint"` | The warnings of Lucid, and the refusal of `--deny-warnings` |
| `"clarinet"` | Clarinet: an error in the generated contract or in a Clarity dependency, a relayed lint (`clarinet:<lint>`), a failure to run it (its binary, its version) |
| `"check"` | `--check` of `lucidc`, `lucidc build` and `lucidc fmt`: a file that is not what `lucidc` would write, and their count |
| `"format"` | A fault of the formatter, which leaves the file as it is |

A compilation stops at the first stage that refuses it, in the order of the table (the syntax and the imports of all its sources together, since v0.14): the names and the lowering report their errors before the type checker, since a type error on a misread program would mislead. A contract refused for its form thus has errors of `syntax`, `imports`, `names` or `lowering`, and none of `types`, which the [mutation trials](testing.md#mutations) read to tell the two kinds of refusal apart; each contract of a build goes through these stages, whatever the others give (v0.14). The warnings of Lucid (`lint`) come once Clarinet has validated the contracts, or after the errors of a refused build, computed whatever the errors since v0.14 (but `deep-nesting`, which needs the Clarity of a contract that the lowering refused, and without the refusal of `--deny-warnings`); those of Clarinet (`clarinet`) once it has validated the contracts; as in the human format.

Under `--deny-warnings`, the warnings keep their severity, followed by the refusal, an error without a position, as in the human format. The error of a Clarity dependency has the range that Clarinet gives in its `.clar` file; an error that Clarinet finds in the generated contract is placed at the Lucid source that produced the faulty Clarity, its range given by the source map of the generated contract (the expression, the text of a `clarity` block), or the token where it starts.

### Annotations in GitHub Actions

The first line of a diagnostic, `file:line:column: error: message` or `warning[name]:`, keeps this form, so that a problem matcher can read it: [.github/lucidc-problem-matcher.json](../.github/lucidc-problem-matcher.json) turns each diagnostic of a step into an annotation of the run, at its file and line, with the name of a warning as its code. The continuous integration of Lucid registers it around `lucidc build --check` of the examples only, since the test suites print refused programs on purpose:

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
