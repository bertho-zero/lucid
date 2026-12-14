# Contributing to Lucid

Lucid is small and verified end to end: every change is checked against Clarinet, the simnet and a corpus of real contracts. This page lists what you need, the commands that must pass, and the rules that keep the produced Clarity trustworthy.

## Requirements

- Rust 1.100.1 with rustfmt, clippy and the target `wasm32-unknown-unknown` (for the playground), on Linux x86-64, where every check below runs; on macOS, the Rust tests and those of the VS Code extension run too. [rust-toolchain.toml](rust-toolchain.toml) pins it: rustup installs it on the first `cargo` command in the repository (or with `rustup toolchain install`).
- [Clarinet 4.3.0](docs/getting-started.md#clarinet) in the `PATH` (the suites check the version; `CLARINET=/path/to/clarinet` or `--clarinet PATH` selects another binary).
- Node.js 24 or later, for the test suites (`tests/`).
- Python 3.12 or later, for `verify.py`, the mutation trials and the corpus measurements.
- A C compiler (`cc`), for the tests of the tree-sitter grammar, which build its parser.

## Build

```bash
cargo build --release --locked      # produces target/release/lucidc
npm ci --prefix tests               # once: Clarinet SDK 4.3.0, Rendezvous 1.2.0, @stacks/transactions, @noble/secp256k1
npm ci --prefix editors/tree-sitter-lucid   # once: the tree-sitter CLI, pinned
npm ci --ignore-scripts --prefix editors/vscode   # once: the client and the tooling of the VS Code extension
npm ci --ignore-scripts --prefix site   # once: Astro, Starlight and the Clarinet SDK for the Web, for the site
wasm/build.sh                          # the playground's compiler, for WebAssembly
wasm/clarinet/build.sh                 # the playground's Clarinet check, from Clarinet's source; its tools downloaded into bin/
npm run build --prefix site            # the site in site/dist, from docs/, target/release/lucidc and those two modules (Clarinet in the PATH)
npm test --prefix site                 # the playground of site/dist, and the tools its pages give an agent, in Chrome (CHROME=/path/to/chromium for another)
```

The suites use `target/release/lucidc`: rebuild it before running them.

The manifest of the examples, [lucid.json](lucid.json), pins the version of `Cargo.toml`: the release, `0.22.0`, and between two releases the version under development, such as `0.23.0-dev` ([Pinning the compiler](docs/project.md#pinning-the-compiler)).

## Verification

All of these must pass before a change is committed:

```bash
cargo build --release --locked
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
node tests/contracts.mjs            # src/contracts.json, the contracts the compiler knows, against the Clarinet SDK
npm test --prefix tests
python3 verify.py
target/release/lucidc fmt --check examples corpus tests --exclude corpus/repro --exclude 'tests/*/invalid'
npm test --prefix editors/tree-sitter-lucid
npm test --prefix editors/vscode
xvfb-run -a npm run test:e2e --prefix editors/vscode   # VS Code itself; without xvfb-run where there is a display
wasm/build.sh && node tests/wasm.mjs   # the playground: lucidc for WebAssembly, against the native compiler, and the check of wasm/clarinet/build.sh, once built, against clarinet check
```

The Lucid sources of the repository are formatted by `lucidc fmt` ([Formatting](docs/formatting.md)): run `lucidc fmt` with the same folders and exclusions before committing. The programs that the compiler refuses on purpose (`tests/*/invalid/`) and the reproductions (`corpus/repro/`) are left out: their text is the test, down to the positions of their diagnostics, and the output of the reproductions is recorded. `npm test --prefix tests` runs, in order: the link checker of the documentation, the documentation snippets (`docs`), every simnet suite (conformance, marketplace, project, modules, aliases, control, flow, depth, naming, stdlib, lists, natives, storage, blocks, assets), the coverage matrix check, the type checker suites (`typing`, `warnings`), the diagnostics as JSON (`messages`), the recovery after a syntax error, under a limit of time and memory (`recovery`), the formatter (`format`), doc comments in the published Clarity (`emission`), the mutation trials and the corpus. The whole run is wrapped by the concordance oracle, which compares the types inferred by the compiler with the interface Clarinet returns for every contract compiled along the way. A single suite runs with `npm run test:<name> --prefix tests` (for example `test:flow`, `test:blocks`, `test:corpus`, `test:links`, `test:docs`). [docs/testing.md](docs/testing.md) describes what each suite verifies.

`npm test --prefix editors/tree-sitter-lucid` generates the parser of the tree-sitter grammar again from its `grammar.js`, runs its corpus and highlight tests, and checks every `.luc` of the repository against the parser of `lucidc`: a file that `lucidc` accepts parses without error, and one that it refuses gives an error or is listed with its reason in `editors/tree-sitter-lucid/test/parsed-refusals.txt` ([its README](editors/tree-sitter-lucid/README.md#testing)); and the operators group as the parser of `lucidc` groups them, on the table of `test/precedence.txt` that the Rust tests check too. `npm test --prefix editors/vscode` tests the VS Code extension: the program that `lucid.path` names and its version, which `lucidc` runs, the real `lucidc lsp` spoken to as the client of the extension does (node:test), the TextMate grammar (`vscode-tmgrammar-test`), its keywords against `src/names.rs` and the tree-sitter grammar, the versions, the schema of `lucid.json` that it contributes against `schemas/`, and the types of its JavaScript (`tsc`) ([its README](editors/vscode/README.md)); `npm run test:e2e --prefix editors/vscode` runs it in VS Code, downloaded the first time into `editors/vscode/.vscode-test/` (git-ignored), against the real server: a diagnostic while a file is typed, then formatting ([Testing](docs/verification.md#the-vs-code-extension)); `npm run package --prefix editors/vscode` builds its `.vsix`. `target/release/lucidc build --check` checks the nine contracts of `examples/clarity/` alone, in a few seconds. After the run, the tree must be unchanged: the marketplace suite compares the six contracts of the sale with `examples/clarity/`, and the corpus suite recompiles the fourteen ports in place, so `git status --short` must show nothing new under `examples/clarity/` and `corpus/`.

## Continuous integration

[.github/workflows/ci.yml](.github/workflows/ci.yml) runs the commands above on each push to `main` and each pull request, on Ubuntu 24.04, with the Rust of `rust-toolchain.toml`, Node.js 24, the Python 3.12 of the runner and Clarinet 4.3.0 downloaded from its release and checked against its SHA-256. After the build, it checks that the published Clarity of the examples, [examples/clarity/](examples/clarity/), is the Clarity compiled now (`lucidc build --check --deny-warnings`, which writes nothing), and that the sources are formatted (`lucidc fmt --check`, as above), with a problem matcher, [.github/lucidc-problem-matcher.json](.github/lucidc-problem-matcher.json), which turns each diagnostic of that step into an annotation of the run ([Annotations in GitHub Actions](docs/project.md#annotations-in-github-actions)). It tests the tree-sitter grammar with the tree-sitter CLI that its `package-lock.json` pins, whose binary it checks against its SHA-256, then the VS Code extension, whose client and tooling it installs without running install scripts, builds its `.vsix`, runs the end-to-end test on the extension that the `.vsix` holds, in the stable VS Code under `xvfb-run`, and keeps the `.vsix` as an artifact of the run (`lucid-vscode`); nothing is published. It then fails if the tree changed: `git status --porcelain` must print nothing, so the committed parser of the grammar is the one of its `grammar.js`. The 2,000 mutation trials are not part of it. A job `macos` builds the compiler on macOS 15, Apple silicon and Intel, with the same Rust and the Clarinet 4.3.0 of each, and runs `lucidc build --check --deny-warnings`, `cargo test` and the tests of the VS Code extension, and `cargo fmt --check` on Apple silicon. A third job builds the site, [site/](site/), with Clarinet, the compiler for WebAssembly and Clarinet's check of the playground (`wasm/clarinet/build.sh`, its crates, its build and its tools in a cache of their own), compares that check with `clarinet check` (`node tests/wasm.mjs`), checks its links and runs its playground and the tools that its pages give an agent in the Chrome of the runner (`npm test --prefix site`); [.github/workflows/site.yml](.github/workflows/site.yml) builds it the same way and publishes it on GitHub Pages, on a release tag or by hand.

## Publishing a release

[.github/workflows/extension.yml](.github/workflows/extension.yml) runs on a tag `vX.Y.Z`, or by hand. On the tag of a release, it prepares the GitHub Release of that tag, with the binaries of `lucidc`, and publishes the VS Code extension (below). The release stays a draft, which only the maintainer sees, until they read it and publish it.

- **Its job `binaries`** builds `lucidc` on the runner of each platform, `ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-15` and `macos-15-intel`, with the Rust of `rust-toolchain.toml`, without cache, its symbols stripped. For Linux, it builds against musl, `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, so the binary is statically linked and runs on any distribution; a step fails if `file` does not say so. Each archive, `lucidc-darwin-arm64.tar.gz`, `lucidc-darwin-x64.tar.gz`, `lucidc-linux-x64.tar.gz` or `lucidc-linux-arm64.tar.gz`, holds `lucidc` at its root, Lucid's licences, and those of the crates compiled in, listed by `wasm/clarinet/licences.mjs`. The binary of the archive then runs with the Clarinet 4.3.0 of its platform: its version must be the tag's, `lucidc build --check --deny-warnings` checks the repository, and a project of `lucidc new` builds. A run by hand on a branch does the same and publishes nothing.
- **Its job `bundle`** packs `lucid.mcpb`, the MCP Bundle of `lucidc mcp` for Claude Desktop ([editors/mcpb/bundle.mjs](editors/mcpb/bundle.mjs)), on `macos-15`: `lipo` joins the binaries of the two archives for macOS into one, their licences must be the same, and the mcpb CLI of [editors/mcpb/package-lock.json](editors/mcpb/package-lock.json) validates the manifest, at the version of `lucidc` with the tools of `src/tools.json`, and packs it. The bundle is extracted and its server run as its manifest says: its version must be the tag's, its tools those of `lucidc mcp`.
- **Its job `platforms`** packs the VS Code extension for each platform of `binaries`, on `ubuntu-24.04`: the `lucidc` of its archive and the licences of its crates extracted into `editors/vscode/bin/` (ignored by git), then `vsce package --target darwin-arm64`, `darwin-x64`, `linux-x64` or `linux-arm64`, into `lucid-vscode-<platform>.vsix`. A step fails if a package is not marked for its platform or if `lucidc` is not executable in it. The end-to-end test runs on the package for `linux-x64`, with `lucid.path` unset: the server must be the `lucidc` it holds. The job `build` packs the universal package, `lucid-vscode.vsix`, without `lucidc`.
- **Its job `release`** runs after `binaries`, `bundle`, `build` and `platforms`, only when the tag is the version of `lucidc` without a pre-release suffix. It writes `SHA256SUMS` of the archives, of the bundle and of the five packages of the extension, attests their provenance (`gh attestation verify lucidc-darwin-arm64.tar.gz --repo bertho-zero/lucid` checks one), writes the `server.json` of the MCP Registry for the bundle at its address in the release, with its SHA-256, and creates the release of the tag as a draft, titled `Lucid X.Y.Z`, with the archives, the bundle, the packages, `SHA256SUMS`, `server.json` and a paragraph that links the section of the changelog, [Getting started](docs/getting-started.md#install), whose lines name these archives, [Editors](docs/editors.md#vs-code), whose lines name the packages, and [Agents](docs/agents.md#claude-desktop).

Once the release is published, the maintainer may list the bundle in the MCP Registry, under `io.github.bertho-zero/lucid`: in a folder holding the `server.json` of the release, `mcp-publisher login github` then `mcp-publisher publish` ([the registry's guide](https://modelcontextprotocol.io/registry/quickstart)). The plugin for Claude Code, [editors/claude-code](editors/claude-code), is read from the default branch of the repository through [.claude-plugin/marketplace.json](.claude-plugin/marketplace.json): its `version`, that of `lucidc` (`tests/agents.mjs` checks it), moves with the version of the release: Claude Code takes a new copy of the plugin only when that string changes.

## Publishing the VS Code extension

[.github/workflows/extension.yml](.github/workflows/extension.yml) publishes the extension of [editors/vscode](editors/vscode/README.md) on the Visual Studio Marketplace and on Open VSX, under the `publisher` of [editors/vscode/package.json](editors/vscode/package.json), `Bertho`. It runs on a tag `vX.Y.Z`, or by hand. Its job `build` builds and tests the universal package as the continuous integration does, the end-to-end test included, and its job `platforms` the package of each platform, which holds `lucidc` (above). Its job `publish` publishes the five packages by Trusted Publishing, with one `vsce publish --packagePath` and one `ovsx publish --packagePath`, each package under the platform that its manifest names, and runs only when the tag is the version of the extension and that version has no pre-release suffix. VS Code installs the package of its platform, and the universal one on the others, Windows, Alpine and `linux-armhf`, where the `lucidc` of the `PATH` or of `lucid.path` runs. `publish` and `release` are the only jobs allowed to ask GitHub for an OIDC token: `publish` for Trusted Publishing, `release` for the attestation. The version is that of `lucidc`, which its tests check: a release such as `0.22.0`, or between two releases a pre-release such as `0.23.0-dev`, for which a run publishes nothing.

What the maintainer does once, with their own accounts:

1. **Visual Studio Marketplace.** On the page of the publisher `Bertho` ([marketplace.visualstudio.com/manage/publishers/Bertho](https://marketplace.visualstudio.com/manage/publishers/Bertho)), *Trusted Publishing*, then *Create*: the repository owner `bertho-zero`, the repository `lucid`, the workflow `extension.yml`, and no environment (unless the job `publish` is given one). No token is stored: `vsce publish --oidc` exchanges the run's OIDC token for a session of a few minutes.
2. **The first release.** Pushing its tag publishes the extension on the Marketplace alone: the step of Open VSX waits for the repository variable `OPEN_VSX`, and says so in the run.
3. **Open VSX**, whose namespace is claimed with the extension already on the Marketplace.
   - Log in at [open-vsx.org](https://open-vsx.org) with GitHub, link an Eclipse account, and sign the Open VSX Publisher Agreement in the settings.
   - Create an access token in the settings, and with it, on your own machine, the namespace: `npx ovsx create-namespace Bertho -p <token>`. Its creator is a contributor; claim its ownership, which Trusted Publishing needs, with a public issue on [EclipseFdn/open-vsx.org](https://github.com/EclipseFdn/open-vsx.org/issues/new/choose), citing the extension on the Marketplace.
   - Open VSX takes Trusted Publishing only for an extension that already has a version, published with a token. Add the token to the repository's secrets as `OVSX_PAT`, set the repository variable `OPEN_VSX` to `true`, and run the workflow by hand on the tag of the release: the Marketplace skips the version it has (`--skip-duplicate`), and Open VSX gets it.
   - Then, as owner, in the settings, *Trusted Publishers*: the namespace `Bertho`, GitHub Actions, the owner `bertho-zero`, the repository `lucid`, the workflow `extension.yml`. Remove `OVSX_PAT`: the next releases publish on both without a token.

## Invariants

- **Byte-identical Clarity.** A change that does not mean to change the language keeps the Clarity of every accepted program identical, byte for byte: the nine contracts of `examples/clarity/` and the fourteen compiled ports of the corpus (`corpus/*/*.clar`). A change that does alter the produced Clarity says so, explains why, and shows the simnet equivalence of the corpus still holds (ten comparisons, ABI included).
- **Concordance oracle: 0 mismatches.** The types inferred by the type checker agree with Clarinet's interface for every compiled contract.
- **Mutations: 0 false positives.** The type checker never refuses a program that Clarinet accepts. `npm test` runs 300 trials (seed 1); a change to the type checker or to the language is also checked with the 2,000 trials recorded in the changelog, `python3 -I tests/typing/mutations.py 2000 2026`, which must report no false positive.
- **Fail closed.** When the compiler cannot establish that a form is correct (an undetermined type, an ambiguous name, a construct whose Clarity would differ from what it seems to say), it refuses it with a message that says what to write, rather than guessing. A check that cannot run fails; it is not skipped.
- **The grammars follow the parser.** A change of the syntax (`src/lexer.rs`, `src/parser.rs`) changes [editors/tree-sitter-lucid/grammar.js](editors/tree-sitter-lucid/grammar.js) and its tests in the same step, with the generated parser, and the TextMate grammar of the VS Code extension, [editors/vscode/syntaxes/lucid.tmLanguage.json](editors/vscode/syntaxes/lucid.tmLanguage.json), with its tests; `test/parsed-refusals.txt` stays exact, and a reserved word of `src/names.rs` is a word of the tree-sitter grammar, highlighted by both.
- **Real output in the documentation.** Every diagnostic, Clarity excerpt or reference of `lucidc doc` shown in the documentation is the actual output of the current compiler. Regenerate it when a message changes. `tests/docs.mjs` checks it for the Lucid programs of README.md, SPEC.md and docs/ and the output shown next to them: write a program as ```` ```lucid ```` (or `lucid error`, `lucid fragment`, `lucid file=PATH`), see [Documentation snippets](docs/testing.md#documentation-snippets). A diagnostic whose program the page does not show gets it in an HTML comment, `<!-- lucid program F.luc` … `-->`, invisible on GitHub and compiled by the suite.

## Writing the docs

The pages of `docs/` are arranged by what the reader comes for: Start, Guides, The language, Using the compiler, Reference. A page of the language teaches; [Storage](docs/storage.md) is the model. Read it before you write one.

- **A page** opens with a short title, then one sentence that says what it covers.
- **A section** has a short noun or task title, one or two sentences on what the form is and when to use it, a small checked snippet, then the Clarity when it teaches something. Add a remark only if the reader needs it.
- **Keep what someone writing or auditing a contract needs**: what aborts, what the compiler warns about, the pitfall that makes a bug, each in the section it applies to.
- **Do not say everything.** Implementer precision (evaluation order, every edge case, the exact text of a refusal that a suite already checks, an internal error of a tool) goes to [SPEC.md](SPEC.md) when it is a rule of the language that SPEC lacks; otherwise it goes nowhere. A table or a list beats a paragraph that chains the rules.
- **No meta and no history in a page that teaches or guides**: no test suites, measurements, timings, step numbers, "since v0.x" or "a candidate for". [How Lucid is verified](docs/verification.md) and [The mainnet, imported](docs/mainnet.md) hold the meta, [CHANGELOG.md](CHANGELOG.md) the history, [PLAN.md](PLAN.md) what comes next.
- **A page describes Lucid as it is, the meta pages included**: no comparison with an earlier version, no "now", "no longer" or "until v0.x", no "(v0.17)" or "(step 18e)" tags, no account of how a fault was found and fixed. A report gives its figures, not their history. Only [the migration notes](docs/migration.md) are about versions.
- **The playground's interface** is said where the reader needs it, in a sentence; it is not described control by control.
- **Judge a page by reading it.** There is no word count or code-ratio target. A step that changes a page rereads the whole section, not only the sentence it adds.

## Generated files

- The parser of the tree-sitter grammar, `editors/tree-sitter-lucid/src/` but `scanner.c`, is generated from its `grammar.js` by `npm run generate --prefix editors/tree-sitter-lucid` (and by its `npm test`): commit it with the grammar.
- The coverage matrix, [docs/coverage-matrix.html](docs/coverage-matrix.html), is checked by `npm test`. When the registry or the coverage cases change, regenerate it with `node tests/coverage.mjs --write` and commit it.
- The skill of the plugin for Claude Code, `editors/claude-code/skills/lucid/SKILL.md`, is its front matter and the `AGENTS.md` that `lucidc new` writes, from the instructions of `src/tools.json` and the headings of the documentation; `npm test` checks it. When they change, rewrite it with `node tests/agents.mjs --write` and commit it.
- The outputs of the reproductions, `corpus/repro/outputs-v0.8.txt`, are checked by `corpus/repro/replay.sh --check`; `corpus/repro/replay.sh` rewrites them when a change is intended.
- The corpus measurements are printed by `corpus/check.sh`; the `corpus/metrics-before-*.txt` files are dated snapshots and are not rewritten.

## Issues and pull requests

Issues are opened with a form: compilation bug, diagnostic, language or feature proposal, documentation ([.github/ISSUE_TEMPLATE/](.github/ISSUE_TEMPLATE/)). A bug that can make a deployed contract lose funds (a miscompilation, a documented diagnostic that is not raised, a non-deterministic output) is reported privately, as [SECURITY.md](SECURITY.md) describes. A pull request lists the checks of this page; its description says whether the produced Clarity changes.

## Commits

One commit per step: each commit leaves the tree building and passing every check above, and its message says what the step changes. Record decisions, measurements and frictions where they belong: the [changelog](CHANGELOG.md) for what a version did, the [roadmap](PLAN.md) for what comes next, and the [friction log](corpus/BACKLOG.md) for what the corpus revealed.

## Licence

By contributing, you agree that your contributions are licensed under the terms of both the [MIT licence](LICENSE-MIT) and the [Apache License, Version 2.0](LICENSE-APACHE), as the rest of Lucid.
