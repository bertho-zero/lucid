# Running the tests

How to run the tests of Lucid: the suites of `tests/`, the Rust tests, the editors and the documentation, and what a contributor writes for the documentation to be checked. What each suite checks and what was measured is in [How Lucid is verified](verification.md).

The suites use `target/release/lucidc` by default; the `LUCIDC` variable designates another binary.

## The suites

`npm test --prefix tests` runs the suites below in this order, then the [concordance oracle](verification.md#concordance-oracle) on every contract they compiled. Each suite can also run alone.

| Suite | Run alone | What it checks |
|---|---|---|
| Documentation links | `npm run test:links --prefix tests` | Every internal link and `#anchor` of the Markdown files of the repository, as `git ls-files` lists them, resolves (`tests/links.mjs`; external links are not fetched) |
| Documentation snippets | `npm run test:docs --prefix tests` | Every Lucid program of README.md, SPEC.md and docs/ compiles, and the Clarity or the diagnostic shown next to it is the actual output (`tests/docs.mjs`) |
| Reference contracts | `node tests/conformance.mjs` | Token and Fallback against their hand-written Clarity, Clarity Coin against the Stacks Cookbook, the published ABI, rejection cases |
| Sale | `npm run test:marketplace --prefix tests` | The example contracts built by `lucidc build`, the purchase flow and its rollback |
| DAO | `npm run test:dao --prefix tests` | The example DAO built with the others: its start, proposals run through its council, the council retired |
| Templates | `npm run test:new --prefix tests` | Each template of `lucidc new` built with `--deny-warnings`, its Clarity that of `examples/clarity/` |
| Projects | `npm run test:project --prefix tests` | `lucid.json`, transitive dependencies, epochs, concurrent builds, the generations kept, `lucidc check` |
| Fetched dependencies | `npm run test:deps --prefix tests` | `lucidc deps add` and `lucidc deps check` against a node copied on disk (`file://`): a contract, a closure, the refusals, a change on the node, a missing file, curl missing |
| Testnet | `npm run test:testnet --prefix tests` | The testnet deployment plan that Clarinet writes for the program of [Deploying on testnet](testnet.md), offline: its remaps and its copies are those of the page |
| Modules | `npm run test:modules --prefix tests` | Imports: structs and constants of a file, contracts and traits by name, `implements`, `unused-import` and the warnings of doc comments in a library, the refused forms |
| Type aliases | `npm run test:aliases --prefix tests` | A contract with type aliases gives the Clarity of the same contract without them; the refused aliases |
| Control | `npm run test:control --prefix tests` | Guards, `require`, `?? return` and exit values, in simnet |
| Control flow | `npm run test:flow --prefix tests` | The three-position rule, against a hand-written Clarity reference |
| Depth | `npm run test:depth --prefix tests` | The depth of the produced Clarity: S1 and the flat form, the warning `deep-nesting` against the simnet, the publication limits against `clarinet check` |
| Naming | `npm run test:naming --prefix tests` | Published names, external names, every naming rule |
| Standard library | `npm run test:stdlib --prefix tests` | STX transfers, context values, value methods, `x!` |
| Lists | `npm run test:lists --prefix tests` | `map`, `filter`, `fold`, `as_max_len`, brackets, against a hand-written Clarity reference |
| Natives | `npm run test:natives --prefix tests` | The primitives written as value methods, operators and roots (hashes, conversions, integers, principals, `r.ok()`, `r.err()`, the bitwise operators, `**`, the signatures, Bitcoin, `contract.hash`), each outcome against a hand-written Clarity reference; the refusals at their position |
| Storage | `npm run test:storage --prefix tests` | Map assignment, compound assignment, spread, supply cap, against a hand-written Clarity reference |
| Blocks and encoding | `npm run test:blocks --prefix tests` | `block.info`, `block.tenure_info`, `block.burn_info`, `from_consensus_buff`, `to_consensus_buff`, against a hand-written Clarity reference |
| Asset outflows | `npm run test:assets --prefix tests` | `as contract`, `restrict assets`, allocations, `burn` |
| Coverage matrix | `npm run test:coverage --prefix tests` | Every Clarity 7 primitive in its Lucid, qualified and embedded forms |
| Type errors | `npm run test:typing --prefix tests` | Each invalid program refused by the type checker, then by Clarinet |
| Warnings | `npm run test:warnings --prefix tests` | Each warning, the lints of Clarinet relayed, `--deny-warnings`, `@allow`, the `allow` field |
| Diagnostics as JSON | `npm run test:messages --prefix tests` | `--message-format json` against the human format on every refused program and every warning, ranges, the stage of each (`origin`), errors without a position, `lucidc check` against the command that would write, the problem matcher of the CI |
| Recovery | `npm run test:recovery --prefix tests` | After a syntax error, the errors of the rest of the file and of the other sources of a build, a module reported once; the parser ends, under a limit of time and memory, on mutations of every source of the repository |
| Formatter | `npm run test:format --prefix tests` | `lucidc fmt` on files, folders, standard input and projects: rewrites in place, `--check` in both formats, refused files, the command line; the sources of the repository formatted |
| Doc comments in the Clarity | `npm run test:emission --prefix tests` | The documented Clarity Coin in the modes `none`, `summary` and `full`: `none` byte for byte the example, the same behaviour in simnet and the cost of each byte of comment; a trait, an imported constant, links; what cannot be published; `doc_comments` in a project |
| Mutations | `npm run test:mutations --prefix tests` | No false positive of the type checker against Clarinet |
| Corpus | `npm run test:corpus --prefix tests` | Fourteen real contracts: ports against originals in simnet |

Before them, `node tests/contracts.mjs` generates again the interfaces of the contracts that the compiler knows, from the Clarinet SDK whose simnet embeds them, without the network, and compares them with [src/contracts.json](../src/contracts.json) (`npm run test:contracts --prefix tests`; `--write` writes them).

## Documentation snippets

`tests/docs.mjs` compiles the Lucid shown in README.md, SPEC.md and the pages of docs/, so that the documentation shows the output of the current compiler. The info string of a fenced block says what it is:

| Block | What the suite does |
|---|---|
| ```` ```lucid ```` | A program: compiled by `lucidc`, validated by Clarinet, without any warning unless the page shows it. A snippet without `contract` (functions, declarations) is compiled inside `contract Snippet { … }`; an HTML comment on the line before it, `<!-- lucid context: … -->`, gives the declarations it names that the page shows elsewhere |
| ```` ```lucid error ```` | A program that the compiler refuses |
| ```` ```lucid fragment ```` | A part of a program (statements, `…`): not compiled |
| ```` ```lucid doc-comments=MODE ```` | A program compiled with `--doc-comments MODE`: the ```` ```clarity ```` block after it appears whole, its comments included, in the Clarity produced |
| ```` ```lucid file=PATH ```` | A file of the page, written at `PATH` for every snippet of the page: a file without `contract` is imported; a contract is compiled, and a snippet that names it (`.service`) is compiled with it (`--dep service=Service.luc`) |
| ```` ```clarity ```` after a program | Each top-level form shown appears, byte for byte, in the Clarity produced |
| ```` ```text ```` after a program, starting with a diagnostic | The error output is exactly that text; the program is compiled under the file name of the diagnostic |
| ```` ```json ```` after a program, starting with a diagnostic as JSON (`{"schema":1,`) | The same, compiled with `--message-format json`, under the file name of its `"file"` |
| `<!-- lucid program F.luc` … `-->` before a ```` ```text ```` of diagnostics | A program that the page describes in prose without showing it, invisible on GitHub: compiled as `F.luc`, its output compared with the block; several in a row give the diagnostics of the block in order (`without=NAME`: compiled without that contract of the page) |
| `<!-- lucid file PATH` … `-->` | A file that the page describes without showing it whole, written at `PATH` for the snippets after it |

A block shows the output of a program when at most two lines of text separate them. Clarinet validates the contracts that a snippet calls from `tests/docs/deps/*.clar`, chosen by the names the snippet writes; the SIP traits, which the compiler ships, need none. To run the suite alone: `npm run test:docs --prefix tests`; `node tests/docs.mjs --list` prints what was done with each block.

## The coverage matrix

With Node.js 24 or later and Clarinet 4.2.0 on the `PATH`, run from the repository root:

```bash
npm ci --prefix tests
npm run test:coverage --prefix tests
```

The command checks that the delivered matrix matches the results; `node tests/coverage.mjs --write` rewrites it from them. To keep the three source projects after the check, run `node tests/coverage.mjs --examples /path/to/new-folder`. In each subfolder, `probe.luc` holds the numbered cases, and `lucid.json` recompiles them with `lucidc build --manifest`. The annotated catalogue is in [cases.mjs](../tests/coverage/cases.mjs), the declarations in [fixtures.mjs](../tests/coverage/fixtures.mjs).

## The oracle and the type checker

```bash
npm test --prefix tests                                    # all the suites, then the oracle
LUCID_ORACLE=/tmp/oracle target/release/lucidc Vault.luc   # keeps the validated Clarinet workspace and the inferred types
node tests/oracle.mjs /tmp/oracle                          # compares this folder
npm run test:typing --prefix tests                         # type checker diagnostics only
npm run test:warnings --prefix tests                       # warnings, --deny-warnings, @allow
npm run test:mutations --prefix tests                      # search for false positives by mutation
```

## The editors

Two suites stand outside `npm test --prefix tests`: `npm test --prefix editors/tree-sitter-lucid` for the tree-sitter grammar, and `npm test --prefix editors/vscode` for the VS Code extension, with `npm run test:e2e --prefix editors/vscode`, which starts VS Code (on Linux, under `xvfb-run -a`) ([The tree-sitter grammar](verification.md#the-tree-sitter-grammar), [The VS Code extension](verification.md#the-vs-code-extension)).

## Replaying the tests

With Clarinet 4.2.0 and Node.js 24 or later, build the compiler, then run the suite. The tests use `target/release/lucidc` by default; the `LUCIDC` variable designates another binary.

```bash
cargo build --release --locked
npm ci --prefix tests
npm test --prefix tests
```

The Rust dependencies are locked for rebuilding the compiler, and [rust-toolchain.toml](../rust-toolchain.toml) pins Rust 1.100.1, with which this edition was built.

```bash
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

The continuous integration replays these commands, then `python3 verify.py`, on each push to `main` and each pull request ([Continuous integration](../CONTRIBUTING.md#continuous-integration)).
