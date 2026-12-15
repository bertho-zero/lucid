# How Lucid is verified

Lucid must write Clarity that does what the Lucid says. This page says what each check establishes, and what was measured in this edition; [Running the tests](testing.md) says how to run them.

- **Each build is validated.** `lucidc` writes a contract only once Clarinet 4.3.0 has analysed it with its dependencies ([Building](project.md#building)).
- **The Clarity behaves as written.** Most suites run a Lucid program in simnet next to the same program written by hand in Clarity, and require the same results, events, state, balances and interface ([The suites](#the-suites)).
- **The type checker agrees with Clarinet.** It infers the types that Clarinet reports on every contract that the suites compile ([Concordance oracle](#concordance-oracle)), and refuses no program that Clarinet accepts ([Mutations](#mutations)).
- **Real contracts behave as their originals.** Fourteen contracts deployed on mainnet are ported and compared in simnet ([Corpus](#corpus)).
- **Refusals are exact.** Each program that the compiler must refuse is checked with its message and its position, and Clarinet confirms each type error ([Type errors](#type-errors)).
- **The documentation shows real output.** Every program of the guide is compiled, and the Clarity and the diagnostics shown next to it are the output of the compiler ([Documentation](#documentation)).

## Concordance oracle

The types that the type checker infers are those that Clarinet reports. For each Lucid contract that the suites compile, `npm test` compares them with the interface of Clarinet: the parameters and the result of each function, public, read-only or private, and the type of each constant, variable, map and token. A mismatch fails the run. The comparison covers the examples, the contracts of the suites and the cases they write, the three projects of the coverage matrix, the programs of [tests/typing/valid](../tests/typing/valid) and [tests/warnings](../tests/warnings), the mutations that stayed valid and the fourteen corpus ports.

In this edition: 515 contracts, 3,987 functions, 9,214 types compared, of which 8,841 are identical and 373 are left to Clarinet (mostly the results of the native functions of the matrix, written in `clarity` blocks), with no mismatch.

The bound `N` of each `to_consensus_buff(x)`, a `Buff<N>?`, is compared like any other type. A contract that the simnet cannot deploy, because a function nests too deep ([Depth](control-flow.md#depth-of-the-produced-clarity)), is accepted without comparison only when the compiler reported those functions with the warning [`deep-nesting`](warnings.md#deep-nesting): 9 in this edition. A project whose dependency deploys only in the chain of the check ([Building](project.md#building)), which the SDK's `initSimnet` does not read, is deployed by the plan that the build kept. The run also fails if a `.luc` file of the repository that compiles alone did not go through the oracle.

## Mutations

The type checker refuses no program that Clarinet accepts. [tests/typing/mutations.py](../tests/typing/mutations.py) looks for such false positives: it modifies a valid contract of the repository at random, then compares the verdict of the type checker with that of Clarinet. A mutation changes:

- a literal: a `u` suffix removed or added, a literal made negative, pushed beyond the bound of an `int` or moved into an expression;
- a type or a value: an annotation removed or added, `ok` changed into `err`, the type of a parameter, swapped arguments, a `?` removed;
- a list: the function given to `map`, `filter` or `fold`, the sequence, the initial value, the bound of `as_max_len`, the index between brackets;
- the control flow: the exit value of `?? return`, a guard inserted in a block, `return` changed into an `if` whose two branches return, the pattern of an `if let`, `else` removed, a `match` branch;
- the storage: an assigned map entry, a compound assignment, the base and the fields of a spread, the supply cap of a token;
- the effects: a function made `readonly`, a contract imported by name called through a constant instead, a read-only function of another contract replaced by a public one;
- a block read or an encoding: the family, the height and the property of a read, the type to decode, the value encoded, the bound of an encoding;
- each of these through type aliases.

The sources write their literals without suffix, so that each mutation moves what the inference must decide, and one trial in four starts from the same program written without any suffix, or with all of them.

Of the 300 trials of the suite, 298 find a site to mutate: 200 are refused by both, 3 by Clarinet only (what stays outside the type checker: the result of a Clarity dependency, the content of a block, conformance to a trait; here, Clarinet says twice that an expression has another type than expected and once that two execution paths return different types), 61 stay valid, 34 are refused for their shape, and none is refused by the type checker alone.

A refusal counts for the shape when it comes from a stage that reports before the type checker. The script reads the `origin` of the errors of each mutation, compiled without Clarinet ([Diagnostics as JSON](project.md#diagnostics-as-json)): `types` for the type checker; `syntax`, `imports`, `names` or `lowering` for the shape. Of the 34, 14 come from the lowering, 7 from the names and 13 from the syntax.

A change of the type checker or of the language is also checked with a larger run ([Invariants](../CONTRIBUTING.md#invariants)). In this edition, 2,000 trials with seed 2026 find 1,998 sites to mutate, and give 1,370 common refusals, 23 refusals by Clarinet only, 415 programs that stayed valid, 190 shape refusals (93 of the lowering, 18 of the names, 79 of the syntax), and no false positive. Of the 23, Clarinet says that an expression has another type than expected (13), that a field is not in a tuple (5), that the interpretation failed at deployment (2), that two execution paths return different types (1), that a trait definition is invalid (1), and that a method does not match the specification of `nft-trait` (1).

## Corpus

Fourteen contracts deployed on mainnet, ported to Lucid, behave as their originals. The ports are compiled for Clarity 7, then compared in simnet with their originals, which run in their own epoch: results, events, balances and ABI, in ten scenarios.

Six of the ports are the contracts of the Esbee DAO system, a pooled pox-5 staker deployed on mainnet in Clarity 6, built as one project ([corpus/esbee-bond-staker](../corpus/esbee-bond-staker)). Its four scenarios run against the pox-5 of the simnet of Clarinet 4.3.0 and the sBTC contracts it embeds, offline, a stub standing for `sbtc-withdrawal`, and compare the balances of every token too.

The run prints the cumulated runtime of each scenario, original against port, and the size of each original and of its port. [corpus/SOURCES.md](../corpus/SOURCES.md) gives the provenance of the contracts, and [corpus/BACKLOG.md](../corpus/BACKLOG.md) the friction log of the ports.

## Warnings on the examples and the corpus

The examples produce no warning: the suites build them with `--deny-warnings`. Their imports and those of the corpus are all used. On the corpus:

- `unchecked-sender` finds nothing to flag. Clarity Coin checks `tx.sender == sender || contract.caller == sender` before its transfer, Collectible checks `contract.caller == sender` before its private `move`, and Megapont `tx.sender == sender` before its private `trnsfr`. The two receipt tokens of the Esbee system burn the receipts of a member after a role check, `require(contract.caller == CONTROLLER, …)`. The other transfers move the tokens of the caller, of the contract or of a principal read from storage.
- `unchecked-insert` finds nothing to flag: the three `insert` of the corpus, in ExecutorDao, Megapont and DaoMultisig, read their result.
- `fold-order`, `unused-allow`, `unreadable-height`, `height-domain`, `unused-doc`, `doc-tag`, `doc-reference`, `doc-errors` and `deep-nesting` find nothing either. The functions given to `fold` follow Clarity's order, each `@allow` silences a warning, no port reads a block at a height, the examples list the errors of each function, and the ports nest at most 12 lists.
- Of the lints of Clarinet, three ports keep what their original declares: two error codes that no function of `zonefile-resolver` returns, `proof-hash` and `mintpass-sale-active` of Megapont, the single-field tuples of `deposits` and an interest rate that no function of `stx-defi` changes. Each is justified by a commented `@allow(clarinet:…)` before `contract`, with the same Clarity.

The eight ports outside the Esbee system carry 14 warnings of Lucid, each handled, and every port is compiled with `--deny-warnings` ([corpus/BACKLOG.md, "Warnings"](../corpus/BACKLOG.md#warnings)). Three binders are renamed with `_`, published `total-due_`, `ok-value_` and `success_`. Eleven warnings are justified by a commented `@allow`, because the port reproduces the original: an `unwrap-panic`, the unlimited `as-contract` of a DAO, `tx-sender` naming the contract. In `approve` of DaoMultisig, each of the two `!` has its own `@allow(unwrap-panic)`.

## Cost of the Clarity Coin transfer

The published Clarity Coin has the same AST as the contract of the Stacks Cookbook, and measures 1,344 bytes against the 2,328 of the Cookbook's, which carries comments. With Clarinet 4.3.0, in `runtime` cost units, a transfer costs 3,770 without a memo and 4,044 with a 34-byte memo, against 4,754 and 5,028 for the Cookbook contract. Padded with a comment to the same size, the Lucid output costs exactly what the original does, in each of the 17 scenarios and each dimension measured: the difference is the bytes read.

To reproduce: `node tests/costs.mjs measurements.json`, its dependencies installed. The SIP-010 scenarios also compare events, responses, circulating supply and balances with the Cookbook contract. The sources of the comparison are in the [provenance of the examples](../examples/standards/SOURCES.md).

## The suites

`npm test --prefix tests` runs the suites below ([The suites](testing.md#the-suites) gives the command of each). Most follow one pattern: they compile a Lucid program, run it in simnet next to a reference written by hand in Clarity, and require the same results, events, state and balances at each step, and the same interface for both contracts. Most also hold programs that the compiler must refuse, one per file, each checked with its message and its position.

### Rust unit tests

The 415 Rust tests check the modules of the compiler one by one; [Running the tests](testing.md#the-rust-tests) lists them by file. Among what they establish:

- **Names convert without loss.** 9,840 generated Clarity names, nearly 11,000 generated Lucid spellings and the 390 names of the corpus and its dependencies make the round trip, character for character.
- **The editor agrees with the compiler.** On every contract of the repository, each of the 5,562 names that the compiler resolves designates the same declaration in the index of the language server.
- **The editor shows what a contract publishes.** On every contract of the repository, the type that an inlay hint shows after a return type is the one of the interface that the type checker infers, which [the oracle](#concordance-oracle) keeps equal to Clarinet's: 164 of the 1,175 public and read-only functions publish another type than the one they declare, 148 by a side that no value constructs, 22 by a bound narrower than declared (8 by both), 2 by a list always empty.
- **The playground answers as the editor.** The language server and the playground's module run the same hover and completion. On the 16,839 names of eleven projects of the repository, the module, after its build, gives the hover of the server, its text and its range, and after each `.` its completion.
- **Warnings do not depend on errors.** Each function of the 76 sources that compile alone is given in turn a type error or a name that names nothing, 1,320 cases: the compiler gives that error alone, then the warnings of the source without it.
- **A syntax error hides nothing.** On every source of the repository and on four seeded mutations of each, the first error is the one of the parser without recovery, and no two errors stand at one position.
- **Publication is safe.** The current and the previous generations are kept and the others removed, never a link or a file of another name, with two and six threads publishing at once.
- **The lowering gives the Clarity it must.** Each rule (the flattening of rule C, `??`, the merged `let`s, `if c { x?; }`, the `and` and the `or` of an `if`, tuples written `{ … }`, the depth) is checked against the Clarity it gives, with the cases that keep the general form.

### Reference contracts

The examples behave as the Clarity they port. Two simnets run the original Clarity Coin of the Stacks Cookbook and its Lucid port, at epoch 4.1, and compare the ABI, 17 scenarios, the error codes, the events in their order, the total supply, the balances of three holders and the ASTs of the two contracts. The NFT and the reader of other contracts run with the two historical traits. A probe checks that a `match` evaluates its subject only once.

Token and Fallback replay the 20 results of their Clarity written by hand, [token.clar](../examples/token.clar), and their ASTs and ABIs are compared. 19 programs must be refused, 17 of them by the type checker, each with its message and position. A contract with nested block comments compiles and Clarinet validates it; an unterminated comment and a stray `*/` give their diagnostics. `tests/costs.mjs`, outside `npm test`, reproduces the [costs of Clarity Coin](#cost-of-the-clarity-coin-transfer).

**Published ABI.** The six interfaces that the SDK returns are compared with a fixed reference, [abi-v0.3.json](../tests/abi-v0.3.json), the interfaces of six Clarity files, at Clarity 7 and epoch 4.1. The functions, their parameters, the maps, the tokens and the variables are identical, with two differences accepted name by name in [abi.mjs](../tests/abi.mjs): the twelve error constants of Token, Collectible and Marketplace have the type `(response none uint)` instead of `uint`, and the variables `last_id` and `last_revision` of Collectible are published `last-id` and `last-revision`. Neither changes what another contract sees, as a constant or a variable is read only by its own contract.

### Sale

The sale of the examples completes, or rolls back. The suite builds the contracts of the examples with `lucidc build`, compares the six of the sale with their Clarity, and runs them: the payment in the VM trace, the refused delivery, the final balances and the events of the receipt, then two purchases in the same block ([examples/SALE.md](../examples/SALE.md)).

### DAO

The example DAO runs only the proposals it should. `tests/dao.mjs` builds the examples with `--deny-warnings` and runs the DAO, its council and its first proposal in a simnet, with three proposals of its own:

- Before the start, no proposal runs, called on the DAO or directly, and only the deployer can start it.
- The start runs the first proposal, which enables the council and makes the deployer a member, and prints its two events. A second start is refused.
- A member has a proposal run through the council, once. A non-member cannot, nor a contract that a member calls. Only the DAO sets the members.
- A proposal then disables the council, whose members can no longer have proposals run.

### Templates

The templates of `lucidc new` stay the examples. `tests/new.mjs` writes each template into a temporary folder, builds it with `--deny-warnings`, without a warning, and compares its Clarity with `examples/clarity/` byte for byte, and its sources with the layout of `lucidc fmt`, Clarity Coin's test file and its entry in `tests` included. A folder that is not empty and an unknown template are refused.

### Testing a project

The TypeScript of [Testing a project](guide-testing.md) runs as the page says. `tests/vitest.mjs` writes each block of the page marked `file=PATH` into a project of `lucidc new`, adds the contract of the page to its manifest, then runs its `npm test`: `lucidc build`, then Vitest on the manifest that the build prints, with the packages of `tests/`, which must be the versions that the page pins. The 7 tests of the page pass, and a build that fails runs none.

### Properties and invariants

A test file reaches the simnet and never the published Clarity. `tests/properties.mjs` builds a contract with and without its test file: `out_dir` holds the same bytes, and the copy in `build/` is that Clarity followed by the 9 forms of the test file, each under `;; #[env(simnet)]`, as written by hand, which Clarinet checks with and without them; the concordance oracle compares the interface of that copy with Clarinet's, the error type of each property included. 12 refusals of a test file stand at their place.

`lucidc test` runs the Rendezvous that `tests/package.json` pins, 1.2.0. On the port of stx-defi, the property of its loans fails at its `assert` with the seed 1, `amount = u1`: a second loan replaces the first, the fault of the original; its invariant finds the contract holding less than half of the deposits with the seed 2. Both failures are read as JSON and by the problem matcher of the continuous integration, and `--regr` replays them. The failure that [Properties and invariants](properties.md) shows is the output of its files. Clarity Coin's two properties and its invariant hold on 300 cases and 300 runs, and so do the five properties and the invariant of the vault of the examples: the rounding of `mul_div_down`, `mul_div_up` and `min`, which it copies from [lib/Math.luc](../examples/lib/Math.luc), the shares that `cost_of` buys, a deposit withdrawn at once paying back no more, and STX held while there are shares. A property that every case discards fails, and so does `?` on `none`; a project whose dependency the SDK's own plan cannot deploy, a project without test file, and Rendezvous missing or of another version are refused.

### Projects

The project commands do what [Building a project](project.md) says. The suite checks:

- the manifest: transitive dependencies, malformed manifests, cycles, the epoch;
- a dependency written in Clarity 2: with the `.json` beside it, it deploys in Clarity 2 next to the Lucid contract and answers it in simnet; without that file, or with a malformed one, the compilation is refused;
- the output kept after a failure, and two compilations at once;
- `out_dir`: the files that `lucidc build` writes there, untouched by a build that changes nothing; `--check` silent and writing nothing, a file edited at its first difference, a missing file, in both formats; the pin of the compiler, a range refused, and the hint of a pin; a published file that would replace an input;
- the generations: the current and the previous ones kept after two and four builds at once, each finding its own, the others removed, and a folder that is not a generation left as it is;
- `lucidc check`: silent and writing nothing, with the diagnostics of `lucidc build`.

### Fetched dependencies

`lucidc deps add` and `lucidc deps check` are tested without the network: `tests/deps.mjs` runs them against a node copied on disk, read by curl under a `file://` URL.

- A contract alone gives its source, its interface and an entry with its height; the rest of the manifest stays byte for byte.
- A contract that calls another one of its deployer and the sBTC token brings the first, and leaves the token to the compiler. The project that calls it builds with these files alone, the result of the call typed by the interface.
- A contract asked for that the node does not have, a contract that the compiler knows, a source that lacks a function of its interface and a dependency already there are refused, and nothing is written.
- `deps check` finds the same files, then a source changed on the node, at its line.
- A contract that names, as values, a contract never deployed and an earlier version of the contract that the project builds: the first recorded as not deployed, the second fetched, and the project built, the field `L` of the interface read as written; `deps check` finds the contract still not deployed, then reports it at its entry once the node has it. A contract that gives one the node does not have to a call records it as not deployed too, and the project builds. The project that rebuilds the contract named back builds too, and in the simnet the dependency recognises the contract being built as the one it names.
- A missing dependency file stops the build with the command that fetches it, and a `PATH` without curl is reported.

### Verified contracts

`lucidc verify` is tested the same way: `tests/verify.mjs` builds a project pinned to the compiler with Clarinet, in each of the three modes of `doc_comments`, and deploys what `out_dir` holds on a node copied on disk, with the interface that the simnet gives, as a node would serve it.

- The Clarity of the manifest's mode is `identical`, exit status 0; under another name too, with `--contract`, and refused without it.
- The Clarity of another mode is `equivalent`, 3, from each mode of the manifest, with the bytes that each call pays more or fewer and the mode that gives the bytes deployed; the same Clarity laid out by hand, a comment added and the commas of its tuple removed, is `equivalent` with no mode.
- A body changed is `different`, 2, at the line of its definition in each text, the interface the same; a parameter added, in a project built for it, gives an interface that differs too; the same text in Clarity 3 is `different`.
- A contract that the node does not have, a manifest that pins another compiler, a project that does not compile and four arguments refused exit with 1.
- Under `--message-format json`, a verdict is one object on standard output, and an error the JSON diagnostic of every command.
- A contract in Clarity 2, its constants in kebab-case, imported by its id with `lucidc import`, is `converted`, 4, its interface compared and not its bytes. A function added to its Lucid makes it `different`, 2, with one compatible change, and a parameter narrowed with one breaking change. Without its first line, or converted from its file, it is compared by its bytes; converted into a project at its id, it is `converted`.

### Interfaces compared

`lucidc abi diff` is tested against a node copied on disk too: `tests/abidiff.mjs` builds a token that implements a trait, with Clarinet, deploys it with the interface that the simnet gives, and compares it with versions of its Lucid.

- A version with a function added, a parameter widened and a result narrowed is `compatible`, exit status 3, each change listed. Clarinet agrees: a contract that calls the old version through a trait of its functions accepts the new one (`clarinet check`).
- A version with a function removed, an access changed, the value of a map changed and a token removed is `breaking`, 2, with its four changes, and the trait that it no longer declares listed as compatible. Alone, a function removed, a parameter narrowed and a result widened are each refused by `clarinet check` where the trait of the old version is expected (`invalid signature for method`). A public function become read-only is accepted there, and refused as a transaction by the simnet. The trait no longer declared, the functions kept, is `compatible`, 3, and a contract that calls through that trait accepts it: Clarity 7 checks the signatures, not the declaration.
- The old version given as its interface file gives the same changes, but for the trait, which an interface file does not say; two deployed versions compared the other way round give the reverse changes, each breaking.
- The 14 ports of the corpus against the interfaces of their originals, which the simnet gives: 7 `same`, and 7 `compatible` by 37 constants renamed to their Lucid spelling and nothing else.
- Eight errors exit with 1: a contract that the node does not have, a Clarity source, a side missing, a side that is neither an id, an interface nor a Lucid source, a Lucid source missing or that does not compile, a file that is no interface, a command that is none. Under `--message-format json`, the verdict is one object, and an error a JSON diagnostic.

### The reference of a contract

`tests/doc.mjs` compares what `lucidc doc` writes with the published Clarity, on the manifest of the repository and on the Esbee project: the 177 public and read-only functions of their 16 contracts are those that the Clarity defines, each under its heading in the Markdown, and the 90 entries of their catalogues the constants that the Clarity defines with an `(err …)` value, each with that value and its row in the Markdown; nothing is written on the error output, and `-o` writes the same Markdown. `--contract` keeps one contract and refuses an unknown one; a contract compiled alone with its `--dep` gives its reference alone; a contract converted from Clarity, its errors written `err(C)`, has them as error codes, with their values, its functions' sets complete; a project that does not compile gives its errors and no reference. A module of functions has its reference: each function with its signature as declared and its doc comment, and its constant with its type; the reference of a contract that imports some lists none of the private copies.

### The documentation searched

`tests/docsearch.mjs` measures `lucidc docs search` on queries whose answers are known: each primitive of Clarity 7 by its name, answered by the sections that write that name as code; each warning and each relayed lint, by its section; each option of the command line that a page names, by those pages; and 108 queries written in an agent's words, at least one for each page, in `tests/docsearch/queries.json`, such as `unwrap! equivalent`, `deny warnings in CI` or `roll back state on failure`. A query is answered at rank *k* when one of its sections is among the first *k* found.

| Queries | Recall at 1 | at 3 | at 5 | Mean reciprocal rank |
|---|---|---|---|---|
| 148 primitives | 90.5 % | 99.3 % | 100 % | 0.951 |
| 31 warnings | 100 % | 100 % | 100 % | 1.000 |
| 31 options | 96.8 % | 100 % | 100 % | 0.984 |
| 108 written | 67.6 % | 88.0 % | 95.4 % | 0.790 |
| All 318 | 84.3 % | 95.6 % | 98.4 % | 0.904 |

The suite fails when a generated query has no answer among the first five, or when fewer than 90 % of the written ones do. The five written queries without one ask in words that their section does not use, or that many sections hold. Three options are named by no page: `--epoch`, `--fail-on-unchecked` and `--output`. A search writes 1,580 tokens on average and 2,733 at most, and takes 23 ms, the process included.

### The agent tools

`tests/mcp.mjs` speaks to `lucidc mcp` as a client of the Model Context Protocol does, one JSON-RPC message per line on its standard input and output, with no SDK. It opens with each handshake, `initialize` and `server/discover`, and lists the tools: those of `src/tools.json`. It calls each tool with an input that the tool takes, one that it cannot use, which gives `isError` and a message that says what to give, and, where the tool compiles, code that does not compile, which is a result with `ok: false`. The documentation tools give the JSON of `lucidc docs`, `lucid_check` the diagnostics of `lucidc check` at the paths given, with Clarinet and without it, a module's among them, checked alone, `lucid_from_clarity` the files of `lucidc import`, byte for byte, from a Clarity file and from a deployed contract of a node copied on disk, and `lucid_new` those of `lucidc new` for each template, but its `AGENTS.md`. A contract that the node does not have, an id that is none and a node that does not answer are refused with what to do. A malformed line, an unknown method, a request of neither era and an unsupported version get their errors; a ping is answered while a call runs; a cancelled call gets no answer; once its input ends, the server answers what it read and exits. Every line of its output is a message, and no tool writes in the project but Rendezvous, which keeps a failure in `.rendezvous-regressions/`.

`tests/agents.mjs` keeps what an agent is given beside the server in step with the compiler. `lucidc docs read` reads the section of a diagnostic's `url`, as `AGENTS.md` says. The plugin for Claude Code is at the version of `lucidc`; its skill is the `AGENTS.md` that `lucidc new` writes, byte for byte, under its front matter; its MCP server and its language server, started as its `.mcp.json` and `.lsp.json` say, answer `initialize`, the first with the tools of `src/tools.json`. The MCP Bundle, staged from the `lucidc` of the build, has a manifest at that version with those tools, and its server, started as the manifest says, lists them; its `server.json` names the bundle at its address in the release, with its SHA-256. A Rust test checks that `AGENTS.md` holds the instructions of `lucidc mcp`, the command of each tool and every section of the pages that a search covers.

### Imported contracts

`lucidc import` (`src/import.rs` and `src/import/cli.rs`) is tested on Clarity written for it, on the corpus, and against a node copied on disk: `tests/import.mjs` runs the command, each import into a folder of its own, and reads its report as JSON.

- 60 hand-written contracts in `tests/import/`, each in the Clarity version that its first line gives, together holding every function and keyword of the registry:
  - 37 convert with no `clarity` block, among them an `and` that runs statements, its value dropped, read and the test of an `if`, an `and` of assignments, what never runs left out, code run at deployment of each kind, written in `init`, a public function named `init` called there, an `as-contract` whose response is read, in each context, a `match` whose branch ends with a comment, a trait whose name has a hyphen, exit values of `unwrap!` computed, which overflow or print where the value is there, bound before it, and a public function named `stx-account` that implements a trait of Clarity 1;
  - 10 keep definitions in blocks: three `let` used as values, a token whose supply cap is an expression, an assignment in an operand of `and` other than the last and in an `or`, what never runs where it alone gives a function its type, an exit value that is not inert inside an operation, a shift that lucidc refuses, and code run at deployment that a constant written after it reads, or that has no Lucid form;
  - 13 are refused, writing nothing: `at-block`, `get-block-info?`, `with-stacking`, a name that Clarity 7 reserves, the function `stx-account` of a trait of Clarity 1 called by the contract, a parameter and a binding named like a definition, and six forms that Clarity 2 admitted and Clarity 7 refuses: the branches of an `if` whose tuples have other fields, written in Lucid, and the same in a definition kept in a `clarity` block, which Clarinet's check of the import refuses at its line of the original, a `fold` whose initial value the default of `default-to` does not fit, `map-set` given four arguments, `replace-at?` given `0x`, and a call given an argument too many.

  Each is imported with the interface that the simnet gives, and checked against the Lucid, the reasons and the migrations that it expects: 48 notes at their line in the Lucid, 47 interfaces found the same by the import itself. Imported again without the interface, the type checker inferring the return types, each gives the same Lucid, or, for the 10, an import still. The 47 converted are built by `lucidc build` with Clarinet and deployed in Clarity 7 beside their originals: the same interfaces, the same 27 data variables after the deployment, and 238 calls with the same results and events, an abort compared by its error.
- The 14 originals of the corpus, imported with their interfaces and the contracts that they call, convert with no `clarity` block, their 681 comments kept, the 6 migrations of executor-dao at their lines, each interface found the same by the import, and `corpus/equivalence.mjs` replays the 10 scenarios against the originals: the ABI and every step identical.
- The command, against a node copied on disk under a `file://` URL, the interfaces those that the simnet gives: a contract in Clarity 2 that calls a contract of its deployer, and names itself and a contract never deployed as values. The project holds the manifest, the Lucid, the contract called with its interface, the other recorded as not deployed and a `.gitignore`, no file of notes; the contract of the deployer is named by its id, the contract itself by its name. `lucidc build` builds it with Clarinet, and in the simnet its interface is the original's and the call through the contract of the deployer answers the same. The Lucid says where it comes from on its first line, its code run at deployment is in `init`, and its two migrations stand under comments at their lines, which the report gives. A folder that exists is refused before any request; `--keep-names` keeps the names of the constants; a refusal at its line and a contract not deployed write nothing; the JSON of a report and of a refusal. A file that calls `.feed` is refused until `--dep` gives it, then written and built. An interface that the Lucid does not give is refused, then written with `--allow-abi-change`, its difference listed; eight arguments are refused, two of them for several ids. Then `--into`, in a project that reads the contract, fetched by `lucidc deps add` with the contract that it calls: that one is refused first, as the contract, deployed in epoch 2.1, uses it; the contract is converted at its id, its files removed, its entry moved to the contracts, the interface of the other written as served, its first line its id; then the other; `lucidc build` builds the project with Clarinet, which deploys each Lucid at its id, and the calls give the results of the originals. The two given in one command, the other first, convert in the same order and write the same files; with a contract that the import refuses after one that it converts, nothing is written. A file of a project is converted under the name that the manifest gives it, its version from the `.json` beside it, the file removed, then one that the manifest does not list, from another folder, and the project built; a contract converted twice, alone or among several ids, and the options of a new project are refused. A contract that a contract it names calls back keeps its original among the dependencies, at its height, and its project is built with Clarinet with every request sent to a proxy that does not answer; converted into a project at its id, it keeps none. That contract and the one that calls it back, given together, convert at their ids in one command, as one command after the other writes them; the project is built with Clarinet and the calls through them give the results of the originals. `lucidc own` makes contracts converted at their ids yours: a contract alone becomes what `lucidc import` writes in a new project but the lines of its address notes, which the command lists, and builds to the same Clarity; in the project of the vault and the feed, the feed alone is a copy, its original kept for the vault at its id, then the vault's run removes both originals, the feed's being named by the vault's only; the launcher of a market that calls it back, both at their ids beside the visitor's market, becomes a copy that calls the visitor's market, and the two originals, which name only each other, are removed. Each is built with Clarinet and called: the results of the originals.

### Testnet

The steps of [Deploying on testnet](testnet.md) give what the page shows, with Clarinet 4.3.0, offline. `tests/testnet.mjs` builds the program of the page into a Clarinet project whose `Clarinet.toml` takes the TOML of the page, and whose cache holds the requirements. `clarinet deployments generate --testnet --manual-cost` then writes a plan:

- its `contract-remaps` are the YAML of the page, with none for the boot address;
- it publishes the SIP-010 trait as a copy under the deployer, in Clarity 1, the excerpt of the page;
- it publishes no copy of `sbtc-withdrawal`, which is remapped, and the contract in Clarity 7.

What Clarinet then publishes needs a node, and is not tested here.

### Type aliases

A type alias changes nothing in the Clarity. The suite compiles [Aliases.luc](../tests/aliases/valid/Aliases.luc), which writes type aliases wherever a type stands, declared in the contract and imported, and [Expanded.luc](../tests/aliases/valid/Expanded.luc), the same contract without them. Both compile with `--deny-warnings`, and their Clarity is the same, byte for byte. [aliases/invalid](../tests/aliases/invalid) holds 19 refused programs: cycles, an unknown type, a name taken twice, an alias used as a value, a public function whose alias is not a `Result`, and the like.

### Modules

Imports give the same Clarity whether a contract is built in its project or alone. The suite builds a project of three contracts, two modules and a Clarity dependency, and runs it in simnet:

- structs and constants imported from the two modules, one importing the other, under aliases, the constants copied in the order of their dependencies;
- a contract imported by name, called from a `readonly` function, compared with `==` and given to a `Trait<I>` parameter;
- a trait imported and implemented, its `use-trait` emitted only where a type names it;
- the contract compiled alone, with `--dep NAME=File.luc`, giving the Clarity of the project.

It then checks the change of a module, the protection of the sources against `-o`, errors in a module at their position, import cycles, `unused-import` in a module, and the refusals of a Lucid dependency given with an address.

A second project, [modules/functions](../tests/modules/functions), holds two contracts that import the functions of [Math.luc](../tests/modules/functions/lib/Math.luc), one of them through another module, built with Clarinet and called in simnet: each function copied once, after those it calls, under its local name, with the constant it reads; a parameter named like a state variable of the contract published under another name; a warning and a type error of a function that both contracts copy reported once, at their line in the module. The module is checked alone by `lucidc check lib/Math.luc`, with nothing to say, then its warning and its error; a type error of a function that one contract imports under another name and the other under its own is reported once, under its own name, and one of a function that a contract does not import refuses its build, which reads the module.

The library of the examples, [lib/Math.luc](../examples/lib/Math.luc), is copied into a contract and called in simnet against a model written with the integers of JavaScript: `min`, `max`, `div_up`, `mul_div_down` and `mul_div_up`, 3,660 calls on the edges of a uint, 0, 1, 2^64 and 2^128 - 1 among them, and on values of every magnitude, each giving the model's result, or aborting where the model says that it does, on a division by zero or a product above the largest uint.

A third, [modules/calls](../tests/modules/calls), holds a module that calls a Clarity dependency, given with its interface, and takes the SIP-010 trait, imported by two contracts and called in simnet against a token of the project: one imports the same contract and the same trait, and holds one `use-trait` under its own alias; the other imports neither, and holds the trait under the alias of the module. The module is checked alone with and without the dependency, a type error of a call to it reported at its line, and a contract unknown to the build refused at its import in the module.

[modules/invalid](../tests/modules/invalid) holds 49 refused programs, among them a `clarity` block, a call of a contract unknown to the build, a trait that the module does not import, a trait unknown to its contract and a name of the contract in a function of a module, `@allow` before one, a function copied for another called or redeclared by the contract, and a trait copied for a function named or redeclared by the contract; [tests/typing/invalid](../tests/typing/invalid) holds a function of a module that transfers STX, and one that calls a contract through a trait, called from a `readonly` function, and two that call each other.

### Control

Early exits keep or roll back the writes as documented. The suite runs [Control.luc](../tests/control/Control.luc) in simnet:

- the value returned by each guard; no write and no event after an exit; the writes before an `ok` exit kept, and those before an `err` exit rolled back;
- `require` and `?? return` on an optional and on a `Result`, in a `let`, an argument, an `if let` and a private function;
- an exit value with effects evaluated only for `none` or `err(…)`: neither write nor event when the value is present.

### Control flow

Every form of control flow behaves as its Clarity written by hand. The suite compiles [Flow.luc](../tests/flow/Flow.luc) with `--deny-warnings` and runs it next to [reference.clar](../tests/flow/reference.clar): 73 steps with the same results, events, state and STX balance, and 29 functions with the same interface. They cover the guards, in a statement `if`, in `as contract`, forty flattened and fifteen nested; `if let` in each of its forms; `match` as a statement; a statement `if` around `x?;` alone, against its twin in the general form; and `?` on an optional. [flow/invalid](../tests/flow/invalid) adds 29 refused forms.

### Code at deployment

`init` runs at deployment as [Code run at deployment](contracts.md#code-run-at-deployment) says. The suite compiles [Deployment.luc](../tests/deployment/Deployment.luc) and [Guarded.luc](../tests/deployment/Guarded.luc) with `--deny-warnings`, Clarinet's check deploying them and so running their `init`, and checks that the forms of `init` come last, a constant written below it among the definitions before them. It deploys them in simnet at epoch 4.1:

- a map entry, a mint and an event set by `init`, and STX sent to the contract and given by it in `as contract`;
- `let _` over an `err`, which stops nothing and undoes nothing, and a public function that undoes its own write;
- the public function named `init`, called from `init`, then by an account;
- a constant written below `init`, which does not see its write;
- Guarded, deployed by its owner, then by another account, whose deployment its `require` stops: no contract, and the transfer made before it undone.

[deployment/invalid](../tests/deployment/invalid) holds 8 refused forms; the response left in `init`, which Clarinet confirms after a `let`, is among the type errors. Two contracts whose `init` stops the deployment in Clarinet's check, by a `require` and by a `?` over a transfer of more than the deployer holds, give one error each, at `init`, with the deployer and the value of the exit.

### Depth

The Clarity stays within what the simnet and Clarinet accept ([Depth of the produced Clarity](control-flow.md#depth-of-the-produced-clarity)). The suite generates programs:

- Eighteen terminal guards with statements keep the nested form (40 lists), and nineteen are lowered flat (5 lists instead of 42). Both run in simnet; the nested form of the nineteen, written by hand, is refused by the simnet.
- Fifteen programs of 17 to 19 nested `if`s around each kind of value are deployed in simnet, and the warning `deep-nesting` is given exactly for the 5 that the simnet refuses, at the first list too deep.
- 64 nested `if`s (132 lists) compile, and 65 are refused at the 133rd list: `clarinet check` accepts the same 132 lists, and refuses one more.
- A tuple `{ … }` in a `clarity` block counts one level for the checker of Clarity and two for its parser, and the compiler refuses it at the same depth.

### Standard library

The standard library does what [its page](stdlib.md) says, in simnet. The suite runs [Stdlib.luc](../tests/stdlib/Stdlib.luc): real STX transfers, a burn and a deposit, with the balances, the events and the three refusal codes of the VM; the context values against the heights of the simnet; calls through a `Trait<I>`; `x!` on each case, its abort rolling back the write before it; each method of a list; and seventeen refusals, each at its position. The Rust tests cover the reserved roots, the `!` and `!=` ambiguity and the refusal of each special form after `clarity::`.

### Lists

`map`, `filter` and `fold` behave as their Clarity written by hand. The suite compiles [Lists.luc](../tests/lists/Lists.luc) with `--deny-warnings` and runs it next to [reference.clar](../tests/lists/reference.clar): 102 steps with the same results, events and balances, and 58 functions with the same interface. They cover `map` on one and several sequences, `filter`, `fold` with every kind of accumulator and the element first, `as_max_len` within and beyond its bound, brackets, `slice`, `replace_at` and chains of `concat`. Then come 24 refusals. Last, each of the 122 active functions is given to `map` in the simnet, and Clarinet accepts by name exactly the 43 that the registry marks `"callback": true`.

### Natives

Each native written as a method, an operator or a root gives the Clarity primitive it stands for. The suite compiles [Natives.luc](../tests/natives/Natives.luc) with `--deny-warnings`, checks its Clarity form by form, and runs it next to [reference.clar](../tests/natives/reference.clar): 102 steps with the same results and events, and 48 functions with the same interface. They cover:

- hashes and conversions, an integer hashed as its 16 bytes checked against Node's SHA-256, `to_ascii` on each kind of value (`"5"`, never `"u5"`), the aborts out of range;
- `sqrt`, `log2`, the bitwise operators, the shifts modulo 128, `**` and its aborts, the compound assignments;
- `r.ok()` and `r.err()` alone, with a default, under `!` and under `?? return`;
- principals built, destructured and tested on three networks, and the hash of a contract's code;
- signatures made by the suite, secp256k1, P-256 and Ed25519, valid and not;
- Bitcoin: the coinbase of the genesis block, its output and txid, and merkle proofs.

Then come 44 refusals, each at its position.

### Storage

Maps, assignments and spreads write what their Clarity written by hand writes. The suite compiles [Storage.luc](../tests/storage/Storage.luc) with `--deny-warnings` and runs it next to [reference.clar](../tests/storage/reference.clar): 50 steps with the same results, events and balances, and 29 functions with the same interface. They cover writes on a new and a present key, `insert`, `set` and `delete`, the compound assignments and their aborts, spreads, the key evaluated before the value, and a capped token: zero supply at the start, a mint up to the cap, an abort beyond it. [storage/invalid](../tests/storage/invalid) adds 24 refused forms.

### Blocks and encoding

Block reads and encodings give what their Clarity written by hand gives, at the same height. The suite checks that the properties of the registry are exactly the 12 that the Clarinet documentation lists, then compiles [Blocks.luc](../tests/blocks/Blocks.luc) with `--deny-warnings` and runs it next to [reference.clar](../tests/blocks/reference.clar) after 120 empty blocks, each call on both contracts in the same block: 85 steps, and 47 functions with the same interface, the 19 bounds `N` that Clarinet infers among them. They cover:

- every property at a past height, at the current height and beyond; the block reward before and after it matures; the two clocks of a block; a height written in a transaction, unreadable in it and readable one block later. `miner_spend_winner` is compiled but not run, as the simnet stops on it;
- decoding each kind of value, and the refusals; a buffer with an extra field decoding into the same order, so that a guard on the hash of the bytes is passed twice;
- encoding: the encoding of `@stacks/transactions` equals that of Clarity, at the bound `N` and below.

[blocks/invalid](../tests/blocks/invalid) adds 23 refused forms.

### Asset outflows

Asset blocks let out only what their allowances allow. The suite runs [Assets.luc](../tests/assets/Assets.luc) in simnet with a third-party contract, [taker.clar](../tests/assets/taker.clar), and checks after each scenario the result, the balances of every party, the events, and which writes survived:

- an outflow within its allowance, one beyond it (`err(0u)`, the body rolled back), one without allowance (`err(128u)`), `all_assets_unsafe`;
- the result handled by `?`, `?? return` and `match`; the body left by `?`, `require` and `?? return`; an exit under an exceeded allowance;
- the sender seen in the bodies, the order of the allowances, nested blocks;
- `restrict assets` against a contract that takes more than allowed;
- a body that ends with a response, read by `match`, `?`, `!` and `?? return`: its `ok` and its `err`, an allowance exceeded, a called contract that fails, in `as contract` and in `restrict assets`.

Twenty-five refusals are checked, each at its position.

### Naming

Names are published as [Naming](naming.md) says, and called by those names. The suite builds [Vault.luc](../tests/naming/Vault.luc), [Client.luc](../tests/naming/Client.luc) and a Clarity dependency, then calls their functions in simnet under their kebab-case names and under the names that `@name` publishes, and makes three calls between contracts: to a Lucid contract, to the Clarity dependency, and through a trait. [naming/invalid](../tests/naming/invalid) holds 52 refused programs, and [naming/valid](../tests/naming/valid) six accepted ones, compiled with `--deny-warnings`, of which 44 fragments of Clarity are checked; among them, fields in capitals declared and read as written, from a struct and from a Clarity dependency, the names of other contracts in mixed case as they publish them, a contract, a function and a trait, and functions named like the keywords of Clarity's types, `optional`, `buff`, `uint` through `@name`, each reading a value annotated with its type, which Clarinet's check of the annotations accepts.

### Type errors

Each type error that the type checker reports, Clarinet reports too. [tests/typing/invalid](../tests/typing/invalid) holds 210 programs, one type error each, with its message and position in a comment (`// expected LINE:COLUMN: error: message`, or `// expected FILE:LINE:COLUMN: error: message` in a module whose function the program copies). The suite checks that the type checker refuses each one, then, with the type checker silent (`LUCID_TYPER=off`), that Clarinet refuses it too. Eleven of them are recursions, which Clarinet refuses without a position: a function that calls itself, cycles through two and three functions, through `map`, `filter` and `fold`, through a private function and through two functions of a module, a constant that reads itself through a function, and the two names that Clarity reads as a function, a property and a type ([Recursion](contracts.md#recursion)); [NotRecursive.luc](../tests/typing/valid/NotRecursive.luc), among the valid programs, holds names that look like a recursion and are none.

### Warnings

Each warning fires where [Warnings](warnings.md) says, and only there. [tests/warnings](../tests/warnings) holds one file per warning, with its positive cases at their exact position, its negative cases, and an `@allow` before a function, before a declaration and before a statement. For each warning, the suite checks the name, the message, the position and the excerpt; the failure under `--deny-warnings`, which writes nothing; and the silence, with the same Clarity, once `@allow` stands before `contract`. It also checks the `deny_warnings` and `allow` fields of the manifest, the errors of `@allow`, no warning on a program that the parser refuses, and no warning on the examples.

For the lints of Clarinet, [Placed.luc](../tests/warnings/clarinet/Placed.luc) checks where and how a relayed lint is placed and worded, and [Relayed.luc](../tests/warnings/clarinet/Relayed.luc) triggers each lint that Lucid relays, nine, and those it does not. Without the `[linter]` section of the project, Clarinet alone reports the lints that Lucid holds back.

### Diagnostics as JSON

The JSON format says exactly what the human format says. `tests/messages.mjs` compiles in both formats each refused program of the suites, 420, and each file of [tests/warnings](../tests/warnings), 22, and checks:

- the same exit status and standard output, each JSON line a complete object of schema 1, valid against its [JSON Schema](#json-schemas), its `rendered` texts the human output;
- each range within its file, its lines and columns in agreement with its offsets;
- the `origin` of each diagnostic: a warning from `lint` or `clarinet`, a type error from `types`, the other refusals from the syntax, the imports, the names or the lowering;
- the `code` of each diagnostic: the name of a warning; for an error, one of the codes of [Diagnostics as JSON](project.md#diagnostics-as-json), or none;
- the `url` of each diagnostic with a code: the section of its warning, that of the lints of Clarinet for a relayed lint, or the table of the codes;
- `suggestions` and `related`, errors without a position, the errors of a manifest at their place in it, a project, and one diagnostic of each stage but `format`, which no source is known to cause;
- the problem matcher of the continuous integration, which reads each human first line as its JSON says.

In this edition, 607 diagnostics, 599 of them with a range, and 9 errors with a code.

### JSON Schemas

The JSON Schemas of [schemas/](../schemas) describe what lucidc reads and writes, as far as a schema can say it: the manifest, the JSON of `--message-format json`, and the interface beside a dependency. `tests/schemas.mjs` compiles them in the strict mode of Ajv, a validator of JSON Schemas, where a keyword that it does not know fails, and checks:

- the 12 `lucid.json` and the 6 interfaces beside a dependency of the repository, and the 9 blocks of JSON of the documentation, valid;
- what `lucidc check --fix` writes, with a fix and without, and the tables of contents of `lucidc docs`, valid; the same with a field more, another `type` or `schema`, an error named as a warning, or a warning without its name, refused. The suites read the schema of the output closed, each object refusing the fields that it does not name, where the one published is open to a field that a later lucidc adds: a field more is taken by it;
- 31 manifests given to `lucidc check`, Clarinet apart, 6 accepted and 25 refused: the schema of the manifest gives the verdict of lucidc on each. What a schema cannot tell is valid for it and refused by lucidc: a source missing, a name given twice, a pin of another version than the compiler's.

The suites that read a JSON of lucidc check it against its schema: each diagnostic of `tests/messages.mjs`, `tests/project.mjs`, `tests/properties.mjs`, `tests/format.mjs`, `tests/deps.mjs` and `tests/doc.mjs`; each report of `lucidc import` and `lucidc own` (`tests/import.mjs`, the cases and the corpus included), `lucidc verify`, `lucidc abi diff`, `lucidc doc`, and of `lucidc docs`, the 318 searches of its evaluation among them; each manifest that `lucidc new`, `lucidc import` and `lucidc own` write, and the interfaces that `lucidc import` and `lucidc deps add` write beside a dependency, where the suites read them. Two Rust tests hold the schemas to the code: the keys of the manifest, of a contract and of a dependency are those of its parser, and the warnings of `allow` those of the compiler; the fields of a diagnostic are those it writes, its origins the stages of lucidc, and its codes those of the errors.

### Recovery after a syntax error

One syntax error does not hide the others ([Error messages](project.md#error-messages)). Each program of [tests/recovery/invalid](../tests/recovery/invalid) holds several errors, which `lucidc check` reports in their order and nothing else; a project of three contracts gives the error of a module that two of them import, once.

The parser also ends on any input. Every `.luc` of the repository gets four seeded mutations, and one `lucidc fmt --check` reads them all, under a memory limit and a timeout: in this edition, 2,364 mutations of 591 sources, read in 0.1 s, of which 1,260 are refused, 62 with several errors, never two at one position.

### Formatter

`lucidc fmt` changes only the layout, and only of the files it is given. `tests/format.mjs` runs it on files in a temporary folder:

- a file that changes is rewritten in place, with its permissions, through a link, and a formatted file is not written;
- `--check` writes nothing and reports the first line that changes in each file, in both formats; its output on the first example of [Formatting](formatting.md) is the one the page shows;
- a file that the parser refuses stays as it is, while the others are formatted; `-` formats standard input;
- a project, its imports included, its Clarity dependencies untouched, a pin refused; a folder and `--exclude`;
- the sources of the repository are formatted, but those whose text is the test.

The rules of the layout are checked by the Rust tests of `src/fmt/`, and on every `.luc` of the repository: idempotent, with the same tokens, comments, Clarity, warnings and errors. The examples of [Formatting](formatting.md) are formatted by `tests/docs.mjs`.

### The tree-sitter grammar

The tree-sitter grammar parses what `lucidc` parses. `npm test --prefix editors/tree-sitter-lucid`, outside `npm test --prefix tests`:

- generates its parser again, which the continuous integration then finds unchanged;
- checks the tree of each construct of the specification (26 cases) and the highlighting of each kind of token (138 assertions);
- parses every `.luc` of the repository: the 488 files that `lucidc fmt -` accepts parse without an error node, and of the 103 that it refuses, 45 give one and the 58 others are listed with the rule that the grammar leaves to `lucidc`;
- checks that the operators group as in `lucidc`, on the mixed expressions of `test/precedence.txt`;
- checks its version, and its words and roots against those of the compiler.

### The VS Code extension

The extension speaks to the real language server as VS Code does. `npm test --prefix editors/vscode`, outside `npm test --prefix tests`, runs without VS Code:

- 9 tests that find the compiler that `lucid.path` names and its version, choose the `lucidc` that runs, by the order of [Editors](editors.md#vs-code) and with a `lucidc` held by the package that is not executable, fails or prints no version, then speak to the real `lucidc lsp` as the client of the extension does: its capabilities, inlay hints among them, an error then the warning that replaces it in an unsaved document, formatting, its exit; and that the schema of `lucid.json` that the extension contributes is the repository's, which its package holds;
- 190 assertions on the TextMate grammar, each word and root of the language coloured as such, and a field in capitals as a field;
- `tsc` on the JavaScript, against the API of VS Code 1.91, and the icon of the package.

`npm run test:e2e --prefix editors/vscode` starts VS Code itself ([The editors](testing.md#the-editors)). In it, [e2e/suite.js](../editors/vscode/e2e/suite.js) waits for the error of the real server, edits the file and waits for the warning, asks the hover, the definition, a completion, a semantic token, an inlay hint and a signature, formats, restarts the server twice at once, and changes a module on disk to see its error go. On Linux, the server is the `lucidc` expected: that of `lucid.path`, or the one that the package of a platform holds. Once VS Code has exited, no server of that workspace may be left running.

### The playground

The compiler built for WebAssembly gives what the native compiler gives, Clarinet apart, for a contract as for a project. `tests/wasm.mjs` compiles through it each example of `lucid.json` and each program of the suite of the documentation, with the same files and options. It also builds through it the projects that `lucidc build` builds: every manifest of the repository, with the files that it reaches (`../deps` for the ports of the corpus), the four templates of `lucidc new`, and 37 projects of its own, most of them refused: a manifest that is not JSON, has an unknown key, pins another version or is missing, an entry without its source or with a name invalid or given twice, a source, a module or a Clarity dependency that the project does not hold, warnings under `deny_warnings`. For each program and each project: the same diagnostics, those of Clarinet aside, an error of a manifest at the same place in it, the same Clarity byte for byte when Clarinet accepts it, and no contract when a stage of Lucid refuses it. Among those projects, a contract deployed at the id of a deployed contract and called by that id, one that names `.name` there, and one at an id that Clarinet deploys itself. In the module, a file that the project does not hold is missing, with the message of the disk. The manifests of `lucidc new` are also edited through it as the page edits them, a contract added, renamed and removed, and `deny_warnings` removed as the site removes it; each edit leaves the rest of the text as it was. Dependencies are fetched through it from a node copied on disk, as `lucidc deps add` fetches them from the same node: the same contracts asked in the same order, a contract never deployed that one gives to a call recorded the same, the same files, the same `lucid.json` and the same refusals. And it formats every `.luc` of the repository, each again with the indentation of its lines removed, the examples cut at 60% of their text, the Lucid files of the programs of the documentation and the `lucid unformatted` blocks of [Formatting](formatting.md), as `lucidc fmt` formats them in a copy: the same text, byte for byte, or the same syntax errors at the same ranges.

The module also imports a Clarity contract as `lucidc import` does. `tests/wasm.mjs` gives it what the command reads, and the command, run without Clarinet, which the module does not have, the same: the 60 cases of `tests/import/`, each as a file with its version and the contracts that it calls, once with its interface, which a simnet gives of the original, and once without; then contracts written for the test on a node copied on disk, imported from their ids, the answers of the node given to the module as the page gives it those of Hiro's API: a contract and the contract of its deployer that it calls, with and without `--keep-names`, `at-block` refused, an interface that differs refused then written with `--allow-abi-change`, a contract that gives one never deployed to a call, a contract that the node does not have, and one that the compiler knows. Each time, the same files, byte for byte, the same report but its folder, or the same diagnostics. And `lucidc import --into lucid.json` in the folder of a project, against the module given its files: a contract called by another deployed in an earlier epoch, refused; that one converted at its id, then the first, and the two given together, the first given first, in the order that the module gives, as *Convert all to Lucid* converts them; a file of a project under its name, and without its version, refused then given it: the same files after, byte for byte, the same files removed, the same report but `into`, or the same diagnostics. And `lucidc own` in the folder of that project against the module: the feed alone, the vault and the feed together, the feed again, the copy already, then the vault, which removes both originals: the same files after, byte for byte, the same files removed and the same report.

The module gives the hover and the completion of the language server, from what its last build kept. `tests/wasm.mjs` speaks to `lucidc lsp` over its standard input and output, as an editor does, on the examples, the Esbee project and the project of the functions of a module, each file open in it: at each of their 14,277 names, the module gives the same hover, its Markdown and its range, or none; at each name and after each `.`, the same items, their labels, kinds and details.

The module searches and reads the documentation as `lucidc docs` does, once given its pages, which it does not hold: those that `lucidc docs export` writes, as the site serves them in `docs-index.json`. For each of the 426 searches of the evaluation above, every query in the default scope and the written ones in all pages, it gives the same JSON as `lucidc docs search`, so the same first five sections in the same order; and the same JSON as `lucidc docs read` for the table of contents, a page, a section and the second part of a long page. Before its pages, it says so; the pages of another version, it refuses.

The module runs the tools of an agent that work in a page, those of `lucidc mcp` but `lucid_test`. `tests/wasm.mjs` checks that it gives them with the same names, titles, descriptions and schemas as `lucidc mcp`, the folder of a project left out and the output a result or a refusal, as WebMCP takes it, and that on 27 inputs of the six tools, taken, unusable or not compiling, it gives what `lucidc mcp` gives without Clarinet: its structured result, or its error. The id of a deployed contract, which `lucidc mcp` fetches, it refuses, naming the playground's tool that fetches one. A tool keeps nothing: the hover of the last build is the same after it.

A call that traps, a fault of the compiler, leaves its instance in no known state. `tests/wasm.mjs` makes each entry trap once in the instance, given an input out of its memory through the exports of the instance, which the test alone wraps: the call gives the fault as the entry gives its failures (`linter` and `tools` throw it), a new instance of the module, compiled once, replaces the old one, and the same call, then a build, give what they gave before. The hover and the completion of a new instance give nothing until its first build, then what they gave before the trap.

With Clarinet, the module gives what `lucidc build` gives, Clarinet's lints and errors included. For each of the 31 projects that the native build gives Clarinet, the report of `clarinet check` on its contracts, and on their annotated copies, is kept and given to the module, as the page gives it what Clarinet's check found: the same diagnostics as `lucidc build`, every one. Seven of those projects are there for Clarinet: the lints of `tests/warnings/clarinet`, relayed at their Lucid source in Lucid terms, one silenced by `@allow` and one `@allow` that silences nothing; errors that only Clarinet finds, in the `clarity` blocks of two contracts at once, in a Lucid annotation that a `clarity` block contradicts, and in a Clarity dependency, at its line in its file; a dependency that does not deploy, named at its file; and a lint that `deny_warnings` refuses. Then Clarinet's check of the playground, built from Clarinet's source, checks each of the 31 projects as the page checks it, from the session that the page prepares before its first check, in the order that the module gives, that of the chain of `lucidc build`'s check: for each of their 148 contracts and dependencies, the diagnostics of `clarinet check`, the same; given to the module, those of `lucidc build`. One of them holds a converted contract whose original a dependency calls back: the original names as values two contracts published after it, one that calls it back and names the other, and the other, published in the same block, which calls the first; both checks publish them by their height, each after what it calls.

The run panel converts its values through the module, and `tests/wasm.mjs` checks each conversion against the native compiler and against Clarinet's VM, in the SDK of `tests/`. Each of 24 Lucid literals, of every type, a struct and a list of lists among them, becomes the Clarity that `lucidc` writes for `const VALUE: T = literal;`, which Clarinet validates; the Lucid that the module writes for that value compiles natively to the same Clarity, and the module reads that Clarity back to the same value; given to the VM as the argument of a function that returns it, the value comes back as it went. Each of 12 refused literals is refused natively too, and the panel gives the native message at its range in the literal; an expression, which compiles natively, is refused, as the panel computes nothing; and a Clarity value that does not fit its type, refused by the module, is refused by the VM as an argument. Each project that the native build validates is then deployed in a simnet of the SDK as the page deploys it: the functions that `build` gives for its contracts and its dependencies, 316 in 21 projects, are those deployed, with the same names, access, parameters and types, but the results that the compiler leaves unknown. The error catalogue that `build` gives each contract, by which the panel names the error that a call returns, is that of `lucidc doc`, for the 43 contracts that the native build builds: 146 errors, each with its names, its value in both languages, whether it is an error code, and the summary of its doc.

The page itself is driven in Chrome by `npm test --prefix site`, on the built site. It checks:

- **Building.** Every example opens as `lucidc new` writes it, without `deny_warnings`, and builds to the Clarity of `examples/clarity/`. An error is underlined and listed with its file, in a contract, a module and `lucid.json`; a warning is listed and the Clarity built, until `lucid.json` denies warnings. *New contract* adds its entry in the layout of the manifest, and a contract written by hand is offered to it, never added. A new empty project builds with no warning, Clarinet accepts it with no lint, it has its own link, and `lucidc build` builds its download.
- **Clarinet.** Clarinet's check validates every contract of the marketplace, and the Clarinet SDK runs a call on one of them, its arguments and its result in Lucid. A lint of Clarinet stands in Problems at its Lucid line, with the origin `clarinet`, and the list of files counts it; `@allow` silences it. An error that only Clarinet finds, in a `clarity` block, stands at its line, and two contracts refused at once are both listed, each in its file. A load of the check or of the SDK that fails says so, and a retry loads it. The check prepares its session while it loads, and the first validation takes a fraction of that time, as the next ones do.
- **Diagnostics.** *Problems* lists by file, those with an error first, then by rule and message, with a count, each place a row with its line of the file, which selects it; the backquotes of a message are code, its `?` leads to a section of [Warnings](warnings.md) that the site has, in a new tab, which its name says; each group folds by the keyboard and stays folded across builds; nothing is wider than the panel at 390 pixels. A place reached by a click or by Enter, or the first error of *Format*, has its line centred in the editor when it was out of view, its start in view across, as an editor goes to a problem; a place well inside the view leaves it where it is, and typing scrolls the least.
- **Hover and completion.** The pointer still over a function shows its signature and the errors it returns with their values, over an error constant its value and the function that returns it, and over the standard library its Clarity and a link to its page; over a squiggle, the problems there come first, as *Problems* shows them, an error on a literal, which has no hover, before the warning there, a warning's `?` opening its section of Warnings in a new tab, and Clarinet's error in a Clarity dependency; Ctrl+K, then Ctrl+I, shows it at the caret, said to a screen reader, and Esc hides it; Ctrl+K opens the site's search outside the editor, and twice in it. The HTML of a doc comment reads as text. Ctrl+Space and `.` open the completion, not a letter; typing filters it, the arrows choose, Enter or Tab writes the item, which one Ctrl+Z takes back, Esc closes it, and Esc then Tab still leaves the editor; the list and the hover stand within the window at 390 pixels.
- **Links, drafts and projects.** A link opens again in another browser, and so does an old link, `#example=collectible&files=…`, in the project that holds that example. Past 8,000 characters, the page offers the download instead, and `lucidc build` builds the `.zip` to the Clarity of the page. A draft survives a reload, with the manifest that it holds; a link of other changes opens as a project of the visitor, once, and never replaces it. *Save as project* copies an example with its edits into a project of the visitor, the example keeping its draft; the project is renamed, kept after a reload, a name taken refused, deleted and brought back by *Undo*. A storage full is said, the change kept in the page, and stored once there is room. Each kind of project, from an example to one whose link is too long, a contract that *Convert it to Lucid* converted by its id, with its dependency converted or not, one converted from Clarity, and a deployed contract converted whole by *Convert all to Lucid*, opens again as it was in each way that a visitor comes back to it: the select, after another, a reload, its link, the history, an unknown id, another browser, a storage full and two tabs, which keep each other's edits and the caret of a file that the other did not change; elsewhere, a link `#convert=…` converts the same project again.
- **Deployed contracts.** *Add dependency* fetches a contract and the one that it calls from Hiro's API, replaced by routes that serve two contracts written for the test: the page writes what `lucidc deps add` writes, a contract of the project calls them, Clarinet's check validates them, and the SDK calls them. A dependency that `lucid.json` names is fetched from its error; a known contract, a 404, the network gone, a 429 and a cancel leave the project as it was. *New project*, *From a Clarity contract…*, opens its form in a view of its own, the select on it, its field focused, *Convert it to Lucid* the first of its two ways, and an empty field refused by each; *Cancel* or Esc leaves nothing, the project shown back as it was, its caret and its scroll. While the form is open, the address is its link, `#deployed=` and the id that its field holds, never Clarity pasted, and *Cancel* or Esc writes back the project's. *Call it from Lucid*, reached by Tab, fetches a contract into a new project, named after it, in one step, and the run panel calls it at once; the link of the form opens it with its id in another browser, the focus on *Call it from Lucid*, and asks nothing of Hiro's API until the reader fetches it, and `#example=deployed` typed by hand opens the form, its link `#deployed=`; a project opens as it is by its link or the select, with no form, whatever it started from, the title of the page its name and its calls offered to replay.
- **The run panel.** The run panel calls a contract written for the test with an argument of each kind, typed in Lucid, a checkbox for a `bool` and a principal from the list of the accounts and the contracts, and its result reads as Lucid writes it; switched to Clarity, the call, the result, the fields and the names read as Clarity writes them, and the switch is kept after a reload. An argument refused stands at its field, in Clarity and in Lucid, and nothing is called. An STX transfer by `wallet_1` shows its cost, its event and the balances that it changed, from those of Clarinet's devnet; *Advance* moves `block.height` and `block.burn_height`; a call that returns `err` is marked, an error of the contract's catalogue with the name of its constant and the summary of its doc, in Lucid and in Clarity, and one that no constant holds, a native one included, alone; and after a change of the contract, *Replay* makes the calls again on it. *Reset chain* gives a new simnet, with its first heights and the balances of the devnet, and *Replay* then makes again the calls made since, and those only.
- **Formatting.** *Format* lays out a contract written without its layout as `lucidc fmt` does, the caret at the same token, by the button and by Shift+Alt+F; the draft and a link carry the text formatted; Ctrl+Z and *Undo* take it back; a file formatted already is left as it is, a syntax error is refused with the error of `lucidc fmt`, and neither `lucid.json` nor a Clarity file is formatted.
- **Conversions:**
  - *Convert to a new project* converts the contract that *Call it from Lucid* has just fetched with no request more, by the module of lucidc that the page loaded at its opening, into the files that `lucidc import` writes from the same contracts on a node on disk, the original beside them at its id; Clarinet validates the project, and the run panel calls the contract converted and the original, with the same result; its link opens it in another browser; after a reload, the page asks for the contracts again, says which, and writes the same project; and *Back to* opens the project converted from; the tab of its Clarity says *same interface* while the build finds it so.
  - *Convert it to Lucid*, by Enter in the field, converts the same contract by its id into the same project, named after it, a cancel leaving nothing; a function added takes *same interface* away, and its link with it; *Convert all to Lucid* converts the feed as `lucidc import --into` converts it once the original's source is out, its interface kept, both tabs keeping *same interface* until a function is added to the feed, undone and done again; its links `#convert=…`, with and without `&deps`, convert the same project in another browser, once, and say another version of lucidc.
  - The link `#convert=…` of a contract that a dependency calls back, published after it, writes the project of `lucidc import`, the original among its dependencies; Clarinet's check publishes the dependencies by their height, each after what it calls, and validates the project as `lucidc build` validates the command's; the run panel calls through them to the original. *Convert all to Lucid* converts the original at its id with the three others, the router, the pool, the original, then a trait that it uses, into the files that `lucidc import --into` writes converting them in that order, each in `deps/`; Clarinet validates them, and the run panel calls through them. The original's Lucid there has the text of the visitor's in `src/`, and the list tells them apart: the visitor's among the files of the project, by its name, the other with the dependencies, by its id. The address that deploys them is a sender after the accounts, and the router, at its id, closes for it and not for `deployer`.
  - From Clarity pasted, *Call it from Lucid* says that it takes an id, and a click or Enter on it does nothing; the form asks its version, the one that its first line says chosen already, the last one chosen remembered, and Enter converts; the project is that of `lucidc import contract.clar --clarity-version 2`, its code run at deployment in `init` and its migrations under their comments, the original beside it in Clarity 2, both called with the same results, its warnings lints on the original until the file is edited, and `lucidc build` builds its download; a `.clar` opened or dropped on the page opens the form with it; `at-block` is refused under the field, and, from the head of a Clarity file, at its line in *Problems*, the line selected, the project as it was, the Clarity pane saying that the editor shows Clarity. A contract called and not given is refused under the field too, with the two ways to give it: the id of the contract, which fetches what it calls, or a project that holds them.
  - *Convert in this project* writes what `lucidc import --into` writes from the same files: a Clarity file under its name, undone; a deployed dependency refused while an older one calls it, then that one converted at its id, then the first, Clarinet validating each and the run panel calling the Lucid at its id, the contracts that name them unchanged, and `lucidc build` builds the download.
  - *Convert all to Lucid*, on the heading of the dependencies of a project that *Call it from Lucid* made, counts them, converts the oracle then the feed into the files that `lucidc import --into` writes in that order, Clarinet validating them and the run panel calling them at their ids, each tab saying *same interface*; *Undo* takes it all back; cancelled while it fetches, or by a change of the project, it leaves the project as it was, the editor read-only meanwhile; it is gone once nothing is left to convert, and beside the select of the files at 390 pixels.
  - *Make it mine*, on the Lucid of a contract at its id, not on the project's own contract nor on `lucid.json`, writes what `lucidc own` writes from the same files, the editor on the copy: the feed, a copy, its original kept for the oracle at its id, which names it; the oracle alone, the line that still names the feed of its deployer counted on the message line, whole at 1,280 pixels and within a phone's width, and a note of the lowest severity at that line, in the editor and in *Problems*, which selects it, gone with *Undo*, moved by a line added above it and removed by an edit of its line; the feed then the oracle, whose copy calls the feed's, both originals removed. Clarinet validates the copies and the run panel calls them by their names; *Undo* gives the project back byte for byte. On the project of a contract that a dependency calls back, converted with its dependencies, the pool made yours calls the visitor's keeper, which names it, the originals untouched; Clarinet validates it and the run panel calls it; and the visitor's keeper is the copy of the keeper at its id already. A project that does not compile and a name taken by a contract of another interface are refused, each with what to do, the two contracts told apart, the project as it was.
  - A trap in the import, made by the test as above, is said where a conversion says why it did not convert, the project as it was, and one in a build stands in *Problems*; lucidc starts again from the module that the page compiled, nothing downloaded, and the next edit builds, *Format* formats and the conversion converts.
- **The tools of an agent.** A `document.modelContext` of the test, put in each page before its scripts, keeps what the page registers with WebMCP and calls it as a browser does. A page of the documentation registers the seven tools of every page with the definitions that the site's module gives, and loads nothing to do so; the first call that needs the module or the documentation loads it, once. A search, a section, a check with and without a compile error, a format, a conversion and the files of a template give what the module gives, and a deployed contract is left to the playground; the link of `lucid_playground_link` opens the playground on a new project holding the files given, and a link past 8,000 characters is refused; each refusal says what to give instead. A page in a frame registers nothing. The playground adds its seven tools and shares its module with them: the project read; a file written shows in the editor and on the message line, as the agent's, with *Undo*, which takes it back, and so does a file deleted; a compile error comes back as diagnostics; a call waits for Clarinet, shows in the run panel and returns its result in Lucid, an `err` by its constant; the chain advances, and a reset forgets the calls. A template, an example, an empty project and one of the files given open as the select opens them, with *Back to* the project shown before, which stays. A deployed contract, from the routes that stand for Hiro's API, is converted, called from Lucid and added as a dependency, as the forms do, its progress said as the agent's with *Cancel*; a contract that the node does not have, the network gone, a 429, a contract that the compiler knows and one already there are refused, each with what to do. Given to `mode: "into"`, the feed and the oracle are converted into the project at their ids, the oracle first, which uses the feed: the files are those that *Convert all to Lucid* writes, and *Undo* gives the project back; an id that the command refuses before the network is refused there before it too, and each refusal says what to give. Two contracts converted at their ids are made yours together, with *Undo*; one is refused while it is Clarity, and an id that the project lacks; made yours alone, the feed keeps its original for the oracle at its id, which the tool reports, and given again, the copy is a contract of the project already. On the home, the exchange of an agent with `lucidc mcp` shows parts of the server's answers to the same calls, and the contract and the fix that they check.
- **The layout.** No page of the free set, the home, Why Lucid, the examples, the editors, the playground and the licences, is wider than a window of 390 or 1,280 pixels. Through all of it, the bar keeps its two lines, the first one unwrapped at 1440 and 1024 px wide; each action replaces the message under it, a refusal and a rename included, in the colour of its outcome; the dependencies stand under their heading with the contracts at an id, a deployed one read-only, without their interfaces; the Clarity pane follows a conversion, and the run panel keeps its function.

### Doc comments in the published Clarity

Doc comments published in the Clarity change nothing but its size and its cost. `tests/emission.mjs` compiles the documented Clarity Coin of [tests/emission](../tests/emission/ClarityCoin.luc) in the three modes: `none` gives [examples/clarity/clarity-coin.clar](../examples/clarity/clarity-coin.clar) byte for byte. The three run the 17 SIP-010 scenarios in simnet with the same results, events and balances, and each call costs one runtime unit and one byte read more per byte of comment ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)):

| Mode | Bytes | Transfer without memo, runtime units | The 17 calls |
|---|---:|---:|---:|
| `none` | 1,344 | 3,770 | — |
| `summary` | 1,743 (+399, +30 %) | 4,169 (+10.6 %) | +6.8 % to +22.5 % |
| `full` | 2,584 (+1,240, +92 %) | 5,010 (+32.9 %) | +21.0 % to +69.9 % |

The suite also refuses the 8 lines that cannot be published, at their position, and builds a project with `doc_comments`.

## Documentation

The output shown in the guide is the output of the compiler. `tests/docs.mjs` compiles every Lucid program of README.md, SPEC.md and docs/, and compares it with the Clarity, the diagnostics or the reference shown next to it; a program shown without diagnostics must compile without a warning ([Documentation snippets](testing.md#documentation-snippets)). In this edition, the 33 pages hold 123 programs compiled, two of them a test file built with its contract, 9 refused as shown, 57 programs not shown whose diagnostics are, and 6 files that others import; 183 forms of Clarity, 68 blocks of diagnostics, two of them as JSON, and 1 reference written by `lucidc doc` are compared exactly; 10 examples of [Formatting](formatting.md) are formatted as shown; 1 fragment is not compiled.

Not checked, and counted with their reason: 1 block of errors of the command line, the 2 Clarity contracts that [Importing a Clarity contract](import.md) imports, the failure that [Properties and invariants](properties.md) shows, which `tests/properties.mjs` checks, and 81 blocks of commands, transcripts, grammar, JSON, YAML, TOML, Lua and TypeScript. Among them are the outputs of `lucidc build` and `lucidc build --check`, whose paths are absolute; those of `lucidc deps add`, `lucidc deps check`, `lucidc verify` and `lucidc abi diff`, which read the network; the TOML and the YAML of [Deploying on testnet](testnet.md), which `tests/testnet.mjs` checks; and the TypeScript and the JSON of [Testing a project](guide-testing.md), which `tests/vitest.mjs` runs ([Testing a project](#testing-a-project)).

## Coverage matrix

Every primitive of Clarity 7 has a Lucid form, compiled and run. The offline [coverage matrix](coverage-matrix.html) gives the Lucid spelling of each Clarity primitive: search for a primitive, open its row, and compare the forms that were compiled and run.

Clarity 7 has 148 active entries in the registry ([primitives.json](../src/primitives.json)). 146 have a Lucid syntax of their own, and the 2 others are aliases of an entry that has one (`element-at` and `index-of`). None needs `clarity::` or a `clarity` block. The 5 historical entries are in the matrix too.

The suite checks names and signatures with Clarinet 4.3.0. It compiles and deploys three projects: the reference Clarity, the Lucid syntax and the qualified forms `clarity::`. Each function that the registry classifies as `"args": "evaluated"` is called through `clarity::` and run; every other entry must be refused by the compiler. Each project runs the same series in simnet, in the same order:

- the 11 declarations are checked at deployment;
- the 137 functions and keywords have examples that run, each checked against a value or a format;
- the results and events of the Lucid and qualified forms are compared with the reference;
- a call to another contract and a call through a trait are covered;
- the Clarity of each case holds the primitive tested.
