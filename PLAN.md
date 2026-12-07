# Lucid roadmap

The goal is to write a Stacks contract in Lucid, read the Clarity it produces, and know which constructs were verified on the VM. Since v0.8 the only target is Clarity 7 at epoch 4.1; the Clarity 6 target (epoch 4.0) was removed. The registry keeps the knowledge of Clarity versions 1 to 7, and a Lucid contract can depend on a contract already deployed in an earlier version.

## Done

The [changelog](CHANGELOG.md) records each version in detail: what changed, why, the facts verified on the VM, and the measurements (corpus, coverage matrix, tests, concordance oracle, mutations).

| Version | Content |
|---|---|
| 0.6 | One type definition shared by several contracts (`import type`) |
| 0.7 | Measured language coverage: the [coverage matrix](docs/coverage-matrix.html) |
| 0.8 | Language core (early exit, guards, error constants), standard library, asset outflows, corpus of eight real contracts; Clarity 7 as the only target |
| 0.9 | Local type checker, inferred integer literals, warnings |
| 0.10 | Lists in Lucid: `map`, `filter`, `fold`, `as_max_len`, indexing |
| 0.10.1 | Fix: the exit value of `?? return` is evaluated only when exiting |
| 0.11 | Consistency: one spelling per thing (naming rule, storage, control flow, strict snake_case) |
| Publication | Repository in English and ready to publish (below) |
| 0.12 | Unified imports, Lucid forms for the last four block-only primitives, effect analysis of `readonly` functions and depth of the produced Clarity, type aliases, the warning `unchecked-sender`, the lints of Clarinet relayed, documentation compiled by the tests (below) |
| First push | Security policy, issue forms, continuous integration (below) |
| 0.13 | Readable published Clarity, every diagnostic with its range and as JSON, the lints of Clarinet at the Lucid source, the published Clarity checked and the compiler pinned, the formatter `lucidc fmt`, `///` doc comments checked and published on request (below) |

## Publication — done

Make the repository publishable without changing the language: same forms, same Clarity output (byte for byte), same diagnostics apart from their wording, same tests.

- *Compiler in English (P1).* Compiler messages, code comments and tests in English; warnings read `warning[name]: message`; test, reproduction and measurement files renamed (`repro/replay.sh`, `repro/outputs-v0.8.txt`, `metrics-before-*.txt`…). Clarity output and test results unchanged.
- *Documentation in English (P2).* A short [README](README.md); a language guide by topic in [docs/](docs/README.md); `Lucid-v0.1.md` renamed and updated as [SPEC.md](SPEC.md); version history and measurements in [CHANGELOG.md](CHANGELOG.md); migration notes in [docs/migration.md](docs/migration.md); [CONTRIBUTING.md](CONTRIBUTING.md) with the verification commands and invariants; the coverage matrix in English (now [docs/coverage-matrix.html](docs/coverage-matrix.html)); a link checker (`tests/links.mjs`) in `npm test`. The French outputs of the v0.7 binary (`corpus/repro/outputs-v0.7.txt`) were removed; git history keeps them.
- *Licences.* Lucid under `MIT OR Apache-2.0` ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)); the original MIT `LICENSE` texts of the corpus contracts published under that licence, in [corpus/LICENSES/](corpus/LICENSES/), next to their provenance ([corpus/SOURCES.md](corpus/SOURCES.md)).
- *Review before going online.* Sources, examples, corpus and provenance, matrix, and the build and test instructions were reviewed, and the git history was audited (secrets, personal data, large or unwanted files).

## v0.12 — unified imports and safety (done, released as 0.12.0)

Released on 2026-12-06, in five steps after Publication. **Summary**, from 0.11.0 to 0.12.0: the coverage matrix has 105 Lucid forms, 43 qualified forms and no entry that needs a `clarity` block (100, 44 and 4); 15 warnings (10), and 11 lints of Clarinet relayed; 156 Rust tests (132); 192 invalid programs confirmed by Clarinet (167), and 177 forms refused at the exact position without Clarinet (96); concordance oracle, 213 contracts and 5,542 types compared (138 and 4,222), no mismatch; 2,000 mutations, no false positive; 88 programs of the documentation compiled and their output compared. At the closing, a struct can no longer take the name of a trait imported under an alias, as a type alias already could not. The table and the detail of each step are in the [changelog](CHANGELOG.md).

**Last step, after a review of StxScript — done (step 12e).** Four items taken from that review ([CHANGELOG.md](CHANGELOG.md)):

- *Warning `unchecked-sender`*: a token of the contract moved or burned from a parameter of a public function that no guard relates to the caller, directly or through a private function; `ft-transfer?`, `nft-transfer?`, `ft-burn?` and `nft-burn?` do not check their sender, unlike `stx-transfer?` (verified in simnet). The corpus and the examples check theirs ([Warnings](docs/warnings.md)).
- *Type aliases*, `type Memo = Buff<34>?;`: a synonym, replaced by its type at each use, shared by files like a struct ([Type aliases](docs/types.md#type-aliases)).
- *Lints of Clarinet relayed*: the `Clarinet.toml` of a build configures them (`[linter]`), without those that Lucid reports itself or that flag its own Clarity; the others are warnings `clarinet:<lint>`, at the Lucid declaration, controlled by `@allow`, `allow` and `--deny-warnings` ([Lints of Clarinet](docs/warnings.md#lints-of-clarinet)).
- *Documentation snippets compiled*: `tests/docs.mjs` compiles the Lucid of README.md, SPEC.md and docs/, and compares the Clarity or the diagnostic shown next to it; info strings `lucid`, `lucid error`, `lucid fragment`, `lucid file=PATH`, and the program of a diagnostic in an HTML comment when the page does not show it ([Testing](docs/testing.md#documentation-snippets)).

**Unified imports — done (step 12d).** One import mechanism, at the top of the file, in the manner of TypeScript ([Contracts, imports and traits](docs/contracts.md#imports)):

- a file is a module: any `.luc` file shares its structs and its pure constants, `import { Quote, ERR_X } from "./types/Sale.luc";`; a constant is copied into each contract that imports it, the constants it uses first, and its integer literals carry their type, so that it does not depend on the importer;
- a contract is imported by its name, `import coin from .clarity_coin;`, each use being the contract literal: a read-only function of an imported contract can be called from a `readonly` function, which a call through a constant cannot (ST5);
- a trait is imported from its contract under a type name, `import oracle, { price_source as PriceSource } from .oracle;`, its `use-trait` emitted when a type names it; `implements` in the contract header declares the traits it implements, by alias or by path;
- a new warning, `unused-import`;
- `use … from`, `import type`, `module` and `implements` among the declarations are refused, with a message giving the new form; examples, corpus and tests migrated, with byte-identical Clarity;
- `--dep NAME=File.luc` compiles the Lucid dependency with the input, instead of reading it as Clarity.

**Two safety points carried over from v0.11 — done (step 12c):**

- *Effect analysis* (ST4): the type checker refuses, in a `readonly` function, everything that the read-only checker of Clarity counts as a write, at its position: the primitives that write in any form (`m.set(k, v)`, a mint, a transfer…), a call of a function whose body writes, followed through the calls, such a function given to `map`, `filter` or `fold`, a call through a trait or a constant, a public function of another contract. Clarinet only refused these until then; the rule was read in stacks-core 4.1.0 and verified with `clarinet check` ([Read-only functions](docs/types.md#read-only-functions-what-clarity-counts-as-a-write); [corpus/BACKLOG.md](corpus/BACKLOG.md), ST4).
- *Nesting depth of the produced Clarity* (F1): a node and `clarinet check` refuse more than 132 nested lists; the simnet of Clarinet, a WebAssembly build, cannot deploy a function body deeper than 41 (`Failed to deserialize vm.Value`, a limit a node does not have). The compiler measures the Clarity it produces: S1 gives way to the flat form beyond the simnet limit, nesting written in the source gets the warning `deep-nesting`, and an error beyond 132 ([Depth](docs/control-flow.md#depth-of-the-produced-clarity); [corpus/BACKLOG.md](corpus/BACKLOG.md), F1).

**The four primitives that still needed a `clarity` block — done (step 12b).** Each has an argument that is a type or a property name. The syntax is the one a design study recommended, then validated: one family per Clarity function under the root `block`, then the property; the type to decode between angle brackets.

| Lucid | Clarity |
|---|---|
| `block.info(h).time` | `(get-stacks-block-info? time h)` |
| `block.tenure_info(h).vrf_seed` | `(get-tenure-info? vrf-seed h)` |
| `block.burn_info(bh).header_hash` | `(get-burn-block-info? header-hash bh)` |
| `from_consensus_buff<T>(b)` | `(from-consensus-buff? <type> b)` |

- Also `to_consensus_buff(x)`, with a `Buff<N>` bound computed from the type of `x`, as Clarity computes it.
- Two warnings: `unreadable-height`, for a height whose information can never be read (for example `block.info(block.height)`, always `none`; the pattern was found in 52 mainnet files), and `height-domain`, for a height of the wrong kind.
- A trait type `Trait<I>` is refused as a decoding target.
- Decoding pitfall documented (D1): `from-consensus-buff?` silently drops an extra tuple field, so a contract that authenticates decoded data must sign the hash of the received bytes ([corpus/BACKLOG.md](corpus/BACKLOG.md)).

The coverage matrix has no entry left that needs a `clarity` block: 105 Lucid forms, 43 qualified forms, 0 blocks (100, 44 and 4 before the step). Detail in the [changelog](CHANGELOG.md).

**Nested block comments — done (step 12a).** `/* … */` comments nest, as in Rust; until then a block comment ended at the first `*/`. Step 12a also writes errors as gcc and clang do, `path:line:col: error: message` (`lucidc: error: message` without a position), completes `--help` and aligns the grammar of the specification with the parser ([CHANGELOG.md](CHANGELOG.md)).

## Before the first push — done

The repository gets what a public project needs to receive reports and changes, without any change to the language or to the produced Clarity ([CHANGELOG.md](CHANGELOG.md)).

- *Security policy* ([SECURITY.md](SECURITY.md)): reports through the private vulnerability reporting of GitHub; only the latest release supported; acknowledgement within 7 days, coordinated disclosure within 90; in scope, a miscompilation, a documented error or warning not raised on its pattern, a non-deterministic output, a refused form accepted with another behaviour (a miscompiled contract can lose funds).
- *Issue forms* ([.github/ISSUE_TEMPLATE/](.github/ISSUE_TEMPLATE/)), the compilation bug first: the `.luc`, the `.clar` produced, the command, `lucidc --version`, the version of Clarinet, the expected and the observed behaviour in simnet; then a diagnostic, a proposal, the documentation. No blank issue; the security policy is linked from the chooser. A pull request template repeats the checks of [CONTRIBUTING.md](CONTRIBUTING.md).
- *Continuous integration* ([.github/workflows/ci.yml](.github/workflows/ci.yml)): the commands of [CONTRIBUTING.md](CONTRIBUTING.md#continuous-integration) on Ubuntu 24.04, with Rust 1.100.1 pinned by `rust-toolchain.toml`, Node.js 24 (Node.js 20 reached its end of life; `engines` asks for 24 or later) and Clarinet 4.2.0 checked against its SHA-256, then `git status --porcelain` empty on the whole tree. Read-only token, actions pinned by commit, a superseded run cancelled.

## v0.13 — tooling and readable Clarity (done, released as 0.13.0)

Released on 2026-12-07, in four steps, 13a to 13d. **Summary**, from 0.12.0 to 0.13.0: the published Clarity reads like hand-written Clarity, with the same behaviour in simnet, the corpus 3.2 % smaller (23,670 bytes, 24,464 before) and 1.39 % cheaper to run over the 161 calls of its scenarios; every diagnostic has a range and shows the line of its source, and is given as JSON with the stage that produced it; the lints of Clarinet stand at the Lucid source, in Lucid terms; the published Clarity is checked by `lucidc build --check` and the compiler pinned in `lucid.json`; `lucidc fmt` formats the sources, the repository's included; `///` doc comments are checked by the compiler and published on request. 19 warnings (15); 196 Rust tests (156); concordance oracle, 250 contracts and 5,860 types compared (213 and 5,542), no mismatch; 2,000 mutations, no false positive; 107 programs of the documentation compiled and their output compared (88). The table and the detail of each step are in the [changelog](CHANGELOG.md).

- *Readable published Clarity — done (13a).* Tuples written `{ a: x }`, consecutive bindings in one `let`, a block of one `require` or assignment written as that form (F3), `x ?? d` as `default-to` for a default without effect, nested `and`, `or` and arithmetic flattened by rule C, and the depth of a tuple counted as Clarity counts it: the same behaviour, shown in simnet; at the end of the step, the corpus 3.1 % smaller and 1.35 % cheaper to run ([changelog](CHANGELOG.md)).
- *Comments in the published Clarity: measured and decided (13a), emitted with the doc comments (13d) — done.* Each byte of a published contract, comment, indentation or code, costs 1 runtime unit and 1 byte of `read_length` at every call that loads the contract, and a `contract-call?` pays for each contract it loads; at deployment, 11 runtime units and 1 byte of `write_length` per byte in the simnet, plus the parse on a node (27 units per byte) and a fee that follows the size of the transaction ([The examples](docs/examples.md): the transfer of Clarity Coin costs 3,770 units at 1,344 bytes, 4,754 at the 2,328 bytes of the Cookbook contract). The porting notes of the corpus would add 4.85 % to its scenarios; the originals are 31.8 % comments. Clarity refuses any non-ASCII byte, even in a comment. Decision: only `///` doc comments may ever be emitted, never `//`; three modes, `none` (the default), `summary` and `full`, recorded in `lucid.json` so that `lucidc build --check` and `lucidc verify` recompile with them; a non-ASCII character in an emitted doc comment is a compile error.
- *`--message-format json` — done (13b-1).* One JSON object per diagnostic and per line, on the error output: schema version, severity, name of a warning, the stage that produced it (`origin`, added at the closing: the command line, the manifest, the syntax, the imports, the lowering, the type checker, the warnings, Clarinet, `--check` or the formatter), message, file, range (lines and columns from 1, the column in characters, offsets in bytes), `suggestions` and `related` (empty until the language server of v0.14 fills them), and the human rendering; every diagnostic has a range, at least the token where it starts, and the human format shows it under the line of the source. For CI, a problem matcher reads the human format, unchanged ([Diagnostics as JSON](docs/project.md#diagnostics-as-json)).
- *Source maps, then the full relay of the lints of Clarinet — done (13b-2).* The generated contract keeps, for each form of its Clarity, the Lucid source it comes from; internal only, no file is written. Each relayed lint stands at the Lucid expression (a tuple type at its braces, a struct of one field once), in Lucid terms, under the stable names `clarinet:<lint>`; `@allow` and `allow` are filtered by Lucid itself, never by emitting `;; #[allow]` comments, which would cost runtime at each call, and an `@allow(clarinet:<lint>)` before a statement silences a lint placed at an expression there. The errors of the generated contract get the same ranges.
- *Published Clarity checked in CI — done (13b-3).* `"out_dir"` in `lucid.json`, where `lucidc build` writes the Clarity to publish; `lucidc build --check`, which writes nothing and fails at the first difference of a published file (and `lucidc FILE.luc -o OUTPUT.clar --check` for one contract); the exact version of the compiler pinned in `lucid.json`, `"lucidc": "0.13.0"`, refused with a message by another version, and suggested by `--check` when it finds a difference without one. The CI of Lucid checks `examples/clarity/` so, and the repository pins `"lucidc": "0.13.0"`; the development builds were `0.13.0-dev` until the closing.
- *Formatter — done (13c).* `lucidc fmt`, lossless (comments, `///`, blank lines kept), idempotent, without options, with `--check`, and the same Clarity before and after on the whole repository. First, in 13c-0b (done), a trailing comma accepted after the last argument and the last parameter, and in `require`, `from_consensus_buff` and `@allow`: every list that a bracket closes can end with one, which the formatter writes in each list it breaks. Then, in 13c-1 (done), its engine: a second reading of the grammar that lays the source out again, checked against the tokens and the comments of the source on every `.luc` of the repository. Then, in 13c-2 (done), the command, `lucidc fmt` (files, `-`, the project of `lucid.json`, `--check`, JSON), and its page, [Formatting](docs/formatting.md). Then, in 13c-3 (done), the repository formatted, and checked in CI. The published Clarity too, in 13c-4 (done): a `match` whose branch spans several lines is broken, so that a `let` in that branch starts on its own line (F8 of [corpus/BACKLOG.md](corpus/BACKLOG.md), closed: in `trnsfr` of megapont-nft, a `let` aligned under a `match` at column 77).
- *Doc comments — done (13d).* `///` comments attached by the parser to the declaration, shown on hover (v0.14), and copied as `;;` in the published Clarity in the modes `summary` and `full` (above), never by default. The format, decided after the study of the step: Markdown in the manner of rustdoc, its first paragraph the summary, `[name]` links to Lucid names, and two tags that the compiler checks, `@param name text` (a parameter, in its snake_case spelling) and `@error ERR_X [text]` (a constant whose value is `err(…)`); the reason of an error is written once, as the doc of its constant. The compiler computes the error constants that each function can return (`require`, `?? return`, `return`, `?` through the functions of the contract); once a function lists one `@error`, the list must match that set. Four warnings, silenced like the others: `unused-doc` and `doc-tag` (13d-1, done: doc comments read and attached, [Documenting a contract](docs/documentation.md)), `doc-reference` (13d-2, done: a `@param`, an `@error` or a `[link]` that names nothing, with the closest names), `doc-errors` (13d-3, done: the `@error` list against the computed set, both ways once the set is complete, for what it leaves out otherwise); no `missing-docs`. Then the emission (13d-4, done): `none` (the default, the Clarity of today byte for byte), `summary` (the first paragraph of each published declaration), `full`, set by `doc_comments` in `lucid.json` or `--doc-comments` for a contract compiled alone, each line `;; text` above its definition, links as published names, `@param token_id text` as `;; @param token-id; text` (the form of Clarigen and of the SIP-014 draft); a non-ASCII character, or a line that Clarinet would read as a directive (`#[`, `@format-ignore`), is an error in an emitted doc; measured on Clarity Coin, +399 bytes and +10.6 % on its transfer in `summary`, +1,240 bytes and +32.9 % in `full`. The six examples documented (13d-5, done), published in the mode `none`. The errors of other contracts and the codes of native operations stay outside the computed set ([v0.14](#v014--editor-next)); `lucidc doc` [later](#later).

## v0.14 — editor (next)

Make Lucid comfortable to write in an editor, on the diagnostics, the source maps and the doc comments of v0.13. In two parts, decided after a design study (step 14a-0): **14a**, the grammars and a minimal VS Code extension that runs the compiler, then **14b**, the language server; adoption (`lucidc new`, guides, a web playground) follows in v0.15.

- *14a-1 — done.* `lucidc check`, which compiles and validates a project or a contract as `lucidc build` and `lucidc FILE.luc` do, Clarinet included, and writes nothing: what an editor runs on each save, since `lucidc build` writes a generation and `out_dir`, and `build --check` needs `out_dir` ([Checking the sources without writing](docs/project.md#checking-the-sources-without-writing-lucidc-check)). With it, `lucidc build` stops accumulating generations: it keeps the active one and the previous one (`PREVIOUS`), and removes the others under a lock, so that no build removes a generation that another is writing ([Build outputs](docs/project.md#build-outputs)). Measured on the projects of the repository: 0.21 to 0.24 s per check with Clarinet, of which the stages of Lucid take 2 to 8 ms, so Clarinet is not skipped on save; a `--no-clarinet`, for diagnostics while typing, belongs to the language server (14b).
- *14a-2 — done.* A tree-sitter grammar, `editors/tree-sitter-lucid/`: the full grammar of the specification, permissive where `lucidc` refuses for naming or the shape of blocks, with an external scanner for nested comments; queries for highlights, injections, locals, tags and folds; parse and highlight tests; and a check of every `.luc` of the repository against the parser (an accepted file parses without error; a refused one gives an error, or is listed with its reason, the list exact). Its generated parser is committed, and the CI regenerates and compares it. Done: 398 accepted files parsed without error, 35 of the 84 refused with an error and 49 listed; a page of the guide, [Editors](docs/editors.md). The version is `0.14.0-dev` until the release, the repository pinned to it.
- *14a-3 — done.* A VS Code extension, `editors/vscode/` (« Lucid for Stacks », language `lucid`): a hand-written TextMate grammar with its tests and a check of its keywords against the compiler and the tree-sitter grammar, the language configuration (`///` continued on Enter), the diagnostics of `lucidc check --message-format json` on save, formatting with `lucidc fmt -` (format on save left to the user). Plain JavaScript, no runtime dependency; its `.vsix` built by the CI as an artifact. Publishing to the Marketplace and Open VSX is decided later. Done, and checked once in VS Code 1.144 ([Editors](docs/editors.md#vs-code)).
- *14a-4 — done.* Closing of 14a: the extension checked by hand in VS Code, from a `.vsix` built locally as the CI builds it: the highlighting of the corpus, the one notice of a compiler that cannot be started and its button to `lucid.path`, an error shown on save at its range and cleared once fixed, a warning with its name, formatting. Found by hand, for 14b: the warnings disappear while the file has an error, since `lucidc` runs its lints after lowering; an unknown name is reported with no suggestion, and with the stage `lowering`.
- *Frictions of the Esbee port: group A and E13 — done.* The four that only make Lucid accept more ([friction log](corpus/BACKLOG.md#the-esbee-dao-system-lucid-013)): a tuple as the value of a `match` arm (E6), a spread after the fields, `{ topic: "x", ...result }` (E7), `from` and `state` as names, with `@name("tx")` in the message of a root (E5), and `_x` on a public or readonly parameter (E4). Then the formatter (E13): a parenthesis that does not fit, or that holds a comment, breaks like the arguments of a call, its content one level deeper and `)` on its own line, `) && size == 20`, `) {` ([Formatting](docs/formatting.md#the-rules)); the port writes a comment before each operand, as the original.

**14b, the language server:**

- *Language server.* The diagnostics and warnings of the compiler, with their ranges, as the JSON of v0.13 gives them, `suggestions` and `related` filled; types on hover, with the doc comment of the declaration; go to definition; completion of the standard library from [primitives.json](src/primitives.json); recovery after a syntax error, so that one error does not hide the rest of the file; the warnings computed even when a later stage fails (only `deep-nesting` needs the lowered Clarity), so that an error does not hide them; a suggestion for an unknown name (the closest one in scope), reported by the stage of names rather than `lowering`.
- *The VS Code extension* as its client, with semantic highlighting from the server.

**Open items recorded during v0.13**, to settle in v0.14 or later:

- The errors that a function returns (`doc-errors`), computed today from the error constants of the contract only: the constants of the other Lucid contracts of a project, and the codes of native operations (`ft-transfer?` returns `err u1` to `err u3`), read from the registry.
- `x ?? d` on a value that is always `none`: still refused by the type checker, a rule of Lucid, though Clarity accepts the `default-to` that 0.13 writes there for a default without effect; a warning may be enough.
- The formatter, layouts found with E13 and left as they were (each changes formatted text that has no parenthesis): a comment between an operator and its operand prints the operator alone on its line; a comment after `=` moves to the first line break of the value; a comment that ends the last argument of a call hugged by it moves after `);`, and that argument is indented one level too far when the call is an operand of a chain; a call that breaks in the condition of an `if` gives `)` then `{` on its own line, where a parenthesis gives `) {`; an own-line comment before the first operand of a bare condition or value goes to the indentation of the statement.
- `lucidc verify` ([later](#later)) and its weaker verdict, the same code with other comments or whitespace, reported as such.

## Later

- `lucidc new --template token|nft|marketplace|dao`: the templates are the examples already tested, compiled with `--deny-warnings` by the suite.
- `lucidc verify 'SP….token'`: recompile with the pinned compiler and compare, byte for byte, with the deployed contract. A weaker second verdict, reported as such: the same code with different comments or whitespace (equal token streams), which behaves the same but does not cost the same at each call.
- The SIP traits shipped with the compiler, and `lucidc deps add 'SP….name'`, which fetches a deployed contract with its version and epoch and pins it.
- Trait conformance checked by Lucid before Clarinet, in Lucid terms, with the exact admission rule of Clarinet.
- Tests written in Lucid, compiled to the conventions of Rendezvous and clarunit, run by the VM.
- `lucidc doc`, with an error catalogue built from the `ERR_` constants.
- Guides: Lucid for Solidity and TypeScript developers, from Clarity to Lucid, auditing the produced Clarity.
- A web playground, the compiler built for WebAssembly, an output not validated by Clarinet shown as such.

## Rejected after review

| Proposal | Why not |
|---|---|
| Generics | A function or an ABI that the source does not show, against a published Clarity read as written |
| Lambdas | Clarity has no closures: `map`, `filter` and `fold` take a named function |
| Ternary operator | `if c { a } else { b }` is already an expression |
| `for` and `while` loops | Clarity has no loops; a bounded walk is `fold`, refused with a message |
| Hidden defaults (a length, a string type, a list bound guessed) | Fail closed: the compiler says what to write instead of guessing |
| `lint --fix` that renames | A name is published: renaming changes the ABI |
| A configurable formatter | The formatter ends the debates of style |
| Mocked tests | The simnet is the oracle: tests run the produced Clarity on the VM |

## Towards v1 — stabilise the public surface

Freeze the grammar, the specification and the ABI naming rules. Extend the examples to the contract families that are still little covered. Document the supported Clarity versions, the ABI naming rules and the migration procedure. Split `src/typer.rs`. The decision to publish a v1 will depend on the measured coverage and on the divergences still open on the target.
