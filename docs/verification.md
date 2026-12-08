# How Lucid is verified

Lucid must write Clarity that does what the Lucid says. Two kinds of checks hold it to that. Every contract that `lucidc` writes has first been validated by Clarinet 4.2.0. And the compiler itself is tested against references it does not control: Clarity written by hand, the interfaces that Clarinet infers, and contracts deployed on mainnet. This page says what each check establishes, and what was measured in this edition. [Running the tests](testing.md) says how to run them.

- **Each build is validated.** `lucidc` writes a contract only once Clarinet has analysed it with its dependencies ([How a build is validated](project.md#how-a-build-is-validated)).
- **The Clarity behaves as written.** Most suites run a Lucid program in simnet next to the same program written by hand in Clarity, and require the same results, events, state, balances and interface ([The suites](#the-suites)).
- **The type checker agrees with Clarinet.** It infers the types that Clarinet reports on every contract that the suites compile ([Concordance oracle](#concordance-oracle)), and refuses no program that Clarinet accepts ([Mutations](#mutations)).
- **Real contracts behave as their originals.** Fourteen contracts deployed on mainnet are ported and compared in simnet ([Corpus](#corpus)).
- **Refusals are exact.** Each program that the compiler must refuse is checked with its message and its position, and Clarinet confirms each type error ([Type errors](#type-errors)).
- **The documentation shows real output.** Every program of the guide is compiled, and the Clarity and the diagnostics shown next to it are the output of the compiler ([Documentation](#documentation)).

## Concordance oracle

The types that the type checker infers are those that Clarinet reports. For each Lucid contract that the suites compile, `npm test` compares them with the interface of Clarinet (`contract interface`): the parameters and the result of each function, public, read-only or private, and the type of each constant, variable, map and token. Any mismatch is a failure. The comparison covers the examples, the contracts of the suites and the cases they write, the three projects of the coverage matrix, the programs of [tests/typing/valid](../tests/typing/valid) and [tests/warnings](../tests/warnings), the mutations that stayed valid and the fourteen corpus ports.

In this edition: 300 contracts, 3,021 functions, 6,932 types compared, of which 6,590 are identical and 342 are left to Clarinet (mostly the results of the native functions of the matrix, written in `clarity` blocks), with no mismatch.

The bound `N` of each `to_consensus_buff(x)`, a `Buff<N>?`, is compared like any other type. A workspace that the simnet cannot deploy, because a function nests too deep (`Failed to deserialize vm.Value`, see [Depth](control-flow.md#depth-of-the-produced-clarity)), is not compared. It is accepted only when the compiler reported those functions with the warning `deep-nesting`: 9 in this edition, from the depth and warnings suites and the program of [`deep-nesting`](warnings.md#deep-nesting). The suite also fails if a compilable `.luc` file of the repository did not go through the oracle. A file without `contract`, which is imported and never compiled alone, is not concerned.

## Mutations

The type checker refuses no program that Clarinet accepts. [tests/typing/mutations.py](../tests/typing/mutations.py) looks for such false positives: it randomly modifies a valid contract of the repository, then compares the verdict of the type checker with that of Clarinet. A mutation changes:

- a literal: a `u` suffix removed or added, a literal made negative, pushed beyond the bound of an `int` or moved into an expression;
- a type or a value: an annotation removed or added, `ok` changed into `err`, the type of a parameter, swapped arguments, a `?` removed;
- a list: the function given to `map`, `filter` or `fold`, the sequence, the initial value, the bound of `as_max_len`, the index between brackets;
- the control flow: the exit value of `?? return` made non-inert, a guard inserted in a statement block with an exit of one type or another, `return` changed into an `if` whose two branches return, the pattern of an `if let` changed, `else` removed, a `match` branch changed;
- the storage: an assigned map entry, a compound assignment, the base and the fields of a spread, written first or last, the supply cap of a token;
- the effects: a public function made `readonly`, a private function made `readonly` (with the source [Effects.luc](../tests/typing/valid/Effects.luc)), a contract imported by name called through a constant instead, and the reverse, a read-only function of another contract replaced by a public one (with the source [Imports.luc](../tests/typing/valid/Imports.luc));
- a block read or an encoding: the family, the height and the property of a block read, the type to decode, the value encoded and the bound of an encoding;
- each of these through type aliases (with the source [Aliases.luc](../tests/typing/valid/Aliases.luc)).

The sources write their literals without suffix, so each mutation moves what the inference must decide. In addition, one trial in four starts from the same program written without any suffix, or with all of them.

Of the 300 trials of the suite, 298 find a site to mutate: 200 are refused by both, 3 by Clarinet only (what stays outside the type checker: the result of a Clarity dependency, the content of a block, conformance to a trait; here, Clarinet says twice that an expression has another type than expected and once that two execution paths return different types), 64 stay valid, 31 are refused for their shape, and none is refused by the type checker alone.

A refusal counts for the shape when it comes from a stage that reports before the type checker. The script compiles each mutation once without Clarinet, with `--message-format json`, and reads the `origin` of its errors ([Diagnostics as JSON](project.md#diagnostics-as-json)): `types` for the type checker; `syntax`, `imports`, `names` or `lowering` for the shape (of the 31, 16 of the lowering, 4 of the names and 11 of the syntax); `clarinet` for a program that reached the validation, which fails on the absent binary. Any other origin, or errors of two stages, stops the script.

A change of the type checker or of the language is also checked with a larger run ([Invariants](../CONTRIBUTING.md#invariants)). In this edition, 2,000 trials with seed 2026 (1,998 find a site to mutate) give 1,372 common refusals, 24 refusals by Clarinet only, 421 programs that stayed valid, 181 shape refusals (94 of the lowering, 17 of the names, 70 of the syntax) and no false positive; Clarinet says of the 24 that an expression has another type than expected (13), that a field is not in a tuple (5), that two execution paths return different types (2), that the interpretation failed at deployment (2), that a trait definition is invalid (1) and that a method does not match the specification of `nft-trait` (1).

## Corpus

Fourteen contracts deployed on mainnet, ported to Lucid, behave as their originals. The ports are recompiled for Clarity 7, then compared in simnet with their originals, which run in their original epoch: results, events, balances and ABI, in ten scenarios.

Six of the ports are the contracts of the Esbee DAO system, a pooled pox-5 staker deployed on mainnet in Clarity 6, built as one project ([corpus/esbee-bond-staker](../corpus/esbee-bond-staker)). Its four scenarios run against the pox-5 of the simnet of Clarinet 4.2.0 and the sBTC contracts that it embeds, offline (a stub stands for `sbtc-withdrawal`, which Clarinet would fetch), and compare the balances of every token as well.

The run prints the cumulated runtime of each scenario, original against port, and the bytes of each original and of its port. [corpus/SOURCES.md](../corpus/SOURCES.md) gives the provenance of the contracts, and [corpus/BACKLOG.md](../corpus/BACKLOG.md) the friction log of the ports.

## Warnings on the examples and the corpus

The examples produce no warning, which the suite checks with `--deny-warnings`. Their imports and those of the corpus are all used. On the corpus:

- `unchecked-sender` finds nothing to flag. Clarity Coin checks `tx.sender == sender || contract.caller == sender` before its transfer. Collectible checks `contract.caller == sender` before giving it to its private `move`, and Megapont `tx.sender == sender` before its private `trnsfr`. The two receipt tokens of the Esbee system burn the receipts of a member after `require(contract.caller == CONTROLLER, …)`, a role check. The other transfers of the corpus move the tokens of the caller, of the contract or of a principal read from storage.
- `unchecked-insert` finds nothing to flag: the three `insert` calls of the corpus (ExecutorDao, Megapont, DaoMultisig) read their result, in a `require` or an `if`.
- `fold-order`, `unused-allow`, `unreadable-height`, `height-domain`, `unused-doc`, `doc-tag`, `doc-reference`, `doc-errors` and `deep-nesting` find nothing either. The functions that the corpus gives to `fold` are written in Clarity's order (`check_err(result, prior)` of SendMany), and each `@allow` of the corpus silences a warning. No port reads a block at a height. The examples are documented, each `@error` listing the errors of its function, and the corpus has no doc comment. The ports nest at most 12 lists.
- Of the relayed lints of Clarinet, three ports reproduce what their original declares: the two error codes that no function of `zonefile-resolver` returns, `proof-hash` and `mintpass-sale-active` of Megapont, the single-field tuples of `deposits` and an interest rate that no function of `stx-defi` changes. Each is justified by a commented `@allow(clarinet:…)` before `contract`, with the same Clarity.

The eight ports of the first survey produced 15 warnings. Each one was handled, and the ports are compiled with `--deny-warnings` ([corpus/BACKLOG.md, "Warnings"](../corpus/BACKLOG.md#warnings)): three binders are renamed with `_` (published `total-due_`, `ok-value_` and `success_`), and twelve warnings are justified by a commented `@allow`, because the port reproduces the original (an original `unwrap-panic`, the unlimited `as-contract` of a DAO, `tx-sender` designating the contract). In `approve` of DaoMultisig, each of the two `!` (T7) has its own `@allow(unwrap-panic)`, before its statement.

## Cost of the Clarity Coin transfer

The published Clarity Coin has the same AST as the contract of the Stacks Cookbook and measures 1,344 bytes, against the 2,328 of the Cookbook's, which carries comments. With Clarinet 4.2.0, in `runtime` cost units, a transfer costs 3,770 without a memo and 4,044 with a 34-byte memo, against 4,754 and 5,028 for the Cookbook contract. Padded with a comment to the same size, the Lucid output costs exactly what the original does, in each of the 17 scenarios and each measured dimension: the difference is the bytes read.

To reproduce: `node tests/costs.mjs measurements.json`, its dependencies installed. The SIP-010 scenarios also compare events, responses, circulating supply and balances with the Cookbook contract. The sources of the comparison are recorded in the [provenance of the examples](../examples/standards/SOURCES.md).

## The suites

`npm test --prefix tests` runs the suites below; [Running the tests](testing.md#the-suites) gives the command of each. Most follow one pattern. They compile a Lucid program, run it in simnet next to a reference written by hand in Clarity, and require the same results, events, state and balances at each step, and the same interface for both contracts. They also hold programs that the compiler must refuse, one per file, each checked with its message and its position, before Clarinet.

### Rust unit tests

The 256 Rust tests check the modules of the compiler one by one; [Running the tests](testing.md#the-rust-tests) lists them by file. Among what they establish:

- **Names convert without loss.** 9,840 generated Clarity names, nearly 11,000 generated Lucid spellings and the 390 actual names of the corpus and its dependencies make the round trip character for character.
- **The editor agrees with the compiler.** On every contract of the repository that the lowering accepts, each of the 5,179 names that it resolves designates the same declaration in the index of the language server.
- **Warnings do not depend on errors.** Each function of the 70 sources that compile alone is given in turn a type error or a name that names nothing (1,264 cases): the compiler gives that error alone, then the warnings of the source without it.
- **A syntax error hides nothing.** On every source of the repository and on four seeded mutations of each, the first error is the one of the parser without recovery, and no two errors stand at one position.
- **Publication is safe.** The active and the previous generations are kept and the others removed, never a link or a file of another name, with two and six threads publishing at once.
- **The lowering gives the Clarity it must.** Each rule (the flattening of rule C, `??`, the merged `let`s, `if c { x?; }`, tuples written `{ … }`, the depth of the published Clarity) is checked against the Clarity it gives, with the cases that keep the general form.

### Reference contracts

The examples behave as the Clarity they port. At epoch 4.1, two independent simnets run the original Clarity Coin of the Stacks Cookbook and its Lucid port. They compare the complete ABI, 17 scenarios, the error codes, the events in their emission order, the total supply and the balances of three holders, and the ASTs of the two contracts. The NFT and the inter-contract reader run with the two historical traits. A side-effect probe checks that a `match` evaluates its subject only once.

Token and Fallback replay the 20 results of their hand-written Clarity, the oracle [token.clar](../examples/token.clar), whose two error constants are `(err u100)` and `(err u101)`; their ASTs and ABIs are compared. 19 programs must be refused, 17 of them by the type checker (a variable written in a `readonly` function among them), each with the expected message and position. A contract with nested block comments compiles, Clarinet validates it and its Clarity is checked; an unterminated comment and a stray `*/` give their diagnostics. `tests/costs.mjs`, outside `npm test`, reproduces the cost measurements of Clarity Coin, at equal source size too ([Cost of the Clarity Coin transfer](#cost-of-the-clarity-coin-transfer)).

**Published ABI.** The six interfaces that the SDK returns are compared with [abi-v0.3.json](../tests/abi-v0.3.json), the interfaces of the six Clarity files of v0.3 deployed in simnet, in the profile of the target, Clarity 7 at epoch 4.1. The functions, their parameters, the maps, the tokens and the other variables are identical. Two differences are accepted, and checked name by name in [abi.mjs](../tests/abi.mjs): the twelve error constants of Token, Collectible and Marketplace have the type `(response none uint)` instead of `uint`, and the two variables `last_id` and `last_revision` of Collectible are published `last-id` and `last-revision`, by the kebab-case conversion. Neither changes what another contract sees: a constant or a variable can only be read by its own contract. A probe checks internal calls after renaming, the scope of the binding and the effects of an optional subject.

### Sale

The sale of the examples completes, or rolls back. The suite uses the Clarinet project that `lucidc build` produces and the six contracts of the sale. It observes the success of the payment in the VM trace, the refused delivery, the final balances and the events of the receipt, then two concurrent purchases in the same block ([examples/SALE.md](../examples/SALE.md)).

### DAO

The example DAO runs only the proposals it should. `tests/dao.mjs` builds the examples with `--deny-warnings`, finds the Clarity of the DAO, its council and its first proposal in `examples/clarity/`, and runs them in a simnet with three proposals of its own, in Clarity:

- Before the start, no proposal runs, called on the DAO or directly, and only the deployer can start it.
- The start runs the first proposal, which enables the council and makes the deployer a member, records its height and prints its two events. A second start is refused.
- A member has a proposal run through the council, once. A non-member cannot, nor a contract that a member calls, in the member's name. Only the DAO sets the members.
- A proposal then disables the council, whose members can no longer have proposals run.

### Templates

The templates of `lucidc new` stay the examples. `tests/new.mjs` writes each template into a temporary folder: its files, the pinned manifest and the sources, which are those of `examples/`. It builds each one with `--deny-warnings`, without a warning, and compares its Clarity with `examples/clarity/` byte for byte, and its sources with the layout of `lucidc fmt`. It also checks the default template, and the refusal of a folder that is not empty and of an unknown template.

### Projects

The project commands do what [Building a project](project.md) says. The suite checks:

- the manifest: transitive dependencies, malformed manifests, cycles; `--epoch 4.1` accepted, `--epoch 4.0` and `"epoch": "4.0"` refused with the migration message;
- a local dependency written in Clarity 2 (`as-contract`, `block-height`): with its adjacent `.json`, it compiles, deploys in Clarity 2 at epoch 2.4 next to the Lucid contract in Clarity 7, and answers it in simnet; without that file, or with a malformed one, the compilation is refused;
- the output kept after a failure, and two concurrent compilations;
- `out_dir`: `--check` before the first build (the files missing, nothing written); the files that `lucidc build` writes there, the contracts written in Lucid as the generation has them, left untouched by a build that changes nothing; `--check` silent and writing nothing (no generation, the same `CURRENT`); an edited file at its first difference, in both formats; the hint of a pin, absent once pinned; the version of the compiler pinned, and another one or a range refused before any source is read; `deny_warnings` under `--check`; `--check` without `out_dir`; a published file that would replace an input; `--check` of a single contract with `-o`;
- the generations: the active one and the previous one kept after two and after four simultaneous builds, each of the two simultaneous ones finding its own, the others removed (a folder left by an earlier compiler included), a folder that is not a generation left as it is;
- `lucidc check`: silent and writing nothing (the same folder listing, `CURRENT` and published files), indifferent to an edited published file and to a missing `out_dir`, with the diagnostics of `lucidc build` under `deny_warnings`, `--check` refused; on a single contract, no Clarity on standard output, and `-o` refused.

The Rust tests of `src/project.rs` check the same rules on the publication itself: a link, a file or a folder of another name never removed, a `PREVIOUS` in another format refused, two and six threads publishing at once, a build waiting while another holds the lock.

### Fetched dependencies

`lucidc deps add` and `lucidc deps check` are tested without the network. `tests/deps.mjs` runs them against a node copied on disk: the answers of `/v2/contracts/interface` and `/v2/contracts/source` as files, under a `file://` URL that curl reads as it reads HTTPS.

- A contract alone gives its source and its interface as served, and an entry with its height; the manifest is otherwise unchanged, byte for byte.
- A contract that calls another one of its deployer and the sBTC token brings the first, with its epoch and version only, and leaves the token to the compiler. The project that calls it builds with these files alone, the result of the call typed by the interface.
- A contract that the node does not have, a boot contract and a SIP trait that the compiler knows, a source that lacks a function of its interface, an id without a contract name and a dependency already there are refused, and nothing is written.
- `deps check` finds the same files, then a source changed on the node, at its line, and writes nothing.
- A missing dependency file stops the build with the command that fetches it, and a `PATH` without curl is reported.

### Testnet

The steps of [Deploying on testnet](testnet.md) give what the page shows, with Clarinet 4.2.0, offline. `tests/testnet.mjs` has `lucidc build` write the program of the page into the `contracts/` of a Clarinet project. Its `Clarinet.toml` takes the TOML of the page, and its cache holds the requirements: the SIP-010 trait that the compiler ships, and the stand-in of `sbtc-withdrawal` of `tests/docs/deps`. Clarinet's proxy is a closed port, so that it reaches no network. `clarinet deployments generate --testnet --manual-cost` then writes a plan:

- its `contract-remaps` are the YAML of the page, with none for the boot address;
- it publishes the SIP-010 trait as a copy under the deployer, in Clarity 1, the excerpt of the page;
- it publishes no copy of `sbtc-withdrawal`, which is remapped;
- it publishes the contract in Clarity 7.

What Clarinet then publishes needs a node, and is not tested here.

### Type aliases

A type alias changes nothing in the Clarity. The suite compiles [Aliases.luc](../tests/aliases/valid/Aliases.luc), a contract that writes type aliases wherever a type stands (parameters, results, a constant, `state`, a map, a token, a `trait`, `let`, `from_consensus_buff<T>`, `clarity<T>`, a trait reference, an alias of an alias, an alias in a struct and a struct in an alias), declared in the contract and imported from a file under another name. It also compiles [Expanded.luc](../tests/aliases/valid/Expanded.luc), the same contract written without them. Both compile with `--deny-warnings` and Clarinet validates them. Their Clarity is the same, byte for byte, and names no alias.

[aliases/invalid](../tests/aliases/invalid) holds 19 refused programs: cycles (direct, through another alias, through a struct), an unknown type, a name taken by a struct, another alias, an imported alias or a trait alias, a struct with the name of a trait alias, an alias used as a value, a name that is not in PascalCase or is a word of the language, braces, a public function whose alias is not a `Result`, a shared alias that holds a trait, `@allow` before an alias, the imports of an unknown or misspelled alias. Two programs of `tests/typing/invalid` check that a type error shows the alias, then its type.

### Modules

Imports give the same Clarity whether a contract is built in its project or alone. The suite builds a project of three contracts, two files without `contract` and a Clarity dependency, and runs it in simnet:

- Structs and constants are imported from the two files, one importing the other, under aliases. The constants are copied in the order of their dependencies, one of them annotated, and a constant that the imported ones use is copied without being imported.
- A contract imported by name is called from a `readonly` function, which the same call through a constant cannot do: the compiler refuses that call and gives the import. It is also compared with `==` and given to a `Trait<I>` parameter.
- A trait is imported and implemented, its `use-trait` emitted only where a type names it.
- The contract compiled alone, its Lucid dependency given by `--dep NAME=File.luc`, gives the Clarity of the project.

The suite then checks the propagation of a change in a file, the protection of the sources against `-o`, errors in a file without `contract` at their position, import cycles through files and through the compiled contract, `unused-import` in a file without `contract` (`@allow` before the import, `allow` of the manifest, `--deny-warnings`), and the refusals of a Lucid dependency given with an address or in `dependencies`. [modules/invalid](../tests/modules/invalid) holds 39 refused programs: `use`, `import type`, `module` and `implements` among the declarations; imports out of place, duplicate, of the wrong form or with a reserved name; collisions with a declaration or a binding; a constant that is not fixed or whose literal has no type; a constant copied for another one read, or redeclared; a function, a variable or a trait imported from a file; an unknown contract; a file compiled without `contract`.

### Control

Early exits keep or roll back the writes as documented. The suite compiles [Control.luc](../tests/control/Control.luc) and runs it in simnet:

- The value returned by each guard; no write and no event after an early exit; the writes before an `ok` exit kept, and rolled back before an `err` exit; `if` without `else`, `else if` chains; the refusal of a `return` that ends a block whose value is read.
- `require` with an error constant, and `?? return` on an optional and on a `Result`, in a `let`, an argument, an `if let` and a private function, with the same checks on the writes; the diagnostics of a malformed exit value.
- An exit value with effects is evaluated only for `none` or `err(…)`. An `err(…)` exit, then an `ok(…)` exit, that write and log, on an optional and on a `Result`, in a public and in a private function, leave neither write nor event when the value is present. An addition that would overflow and a `?` that would propagate do not happen either.

### Control flow

Every form of control flow behaves as its hand-written Clarity. The suite compiles [Flow.luc](../tests/flow/Flow.luc) with `--deny-warnings` (one `@allow` per statement included) and runs it in simnet next to [reference.clar](../tests/flow/reference.clar). The 73 steps give the same results, the same events, the same state and the same STX balance, and the 29 functions of the two contracts have the same interface. They cover:

- guards: in a statement `if` with an `ok` exit (writes kept) and an `err` exit (writes rolled back), with statements outside a terminal block, in the body of `as contract` (an `err` exit, an `ok` exit after a write, an exit abandoned under an exceeded allocation), forty flattened guards and fifteen nested `if`;
- `if let`: terminal (S1) and outside a terminal block (S2), `if let … else if let … else if … else`, `if let ok` and `if let err`, `if let` as a value, S1 with the `_` binder, the general form with `(asserts! false e)`;
- `match`: a statement with one `require` per branch, assignments or an ignored value, and a `match` whose branches all return at the end of a function;
- a statement `if` around `x?;` alone, `(if c (try! x) k)`, against its twin written in the general form `(begin (try! x) true)`: a `bool`, a `uint`, an `int` and an optional as the value of `x?`, the `else` side, `ok` values that go on (`false`, `none`, `some(…)`) and `err` exits after writes (rolled back);
- `?` on an optional in a read-only function.

[flow/invalid](../tests/flow/invalid) adds 29 refused forms: a `return` that ends a block whose value is read (with what reads it), mixed branches, an unreachable statement, `if let` as a value without `else`, a value `match` without `;`, dedicated messages. The type errors of these forms, which Clarinet confirms, are in `tests/typing/invalid`.

### Depth

The produced Clarity stays within what the simnet and Clarinet accept ([Depth of the produced Clarity](control-flow.md#depth-of-the-produced-clarity)). The suite generates Lucid programs:

- Eighteen terminal guards with statements keep S1 (40 lists), and nineteen are lowered flat (5 lists instead of 42). Both run in simnet with the expected result for each guard. The S1 form of the nineteen guards, written by hand, is refused by the simnet (`Failed to deserialize vm.Value`).
- Fifteen programs of 17 to 19 nested `if`s around a number, a string, a buffer, a standard principal and a contract principal are deployed in simnet. The warning `deep-nesting` is given exactly for the 5 that the simnet refuses, at the position of the first list too deep, with the limit of the value. Each kind of value is seen on both sides of its limit.
- 64 nested `if`s (132 lists, where the statement of the deepest `if` is its branch) compile, and 65 are refused by the compiler at the 133rd list. `clarinet check` accepts the same Clarity, and refuses it one list deeper (`AST has too deep of an expression nesting`).
- A tuple `{ … }` written in a `clarity` block counts one level for the checker of Clarity and two for its parser. 131 lists around `{a: u1}` are accepted and 132 refused; 44 levels of `(get a {a: …})` in a constant are accepted (133 for the parser) and 45 refused (136). The compiler refuses them at the brace too deep, as `clarinet check` does.

### Standard library

The standard library does what [its page](stdlib.md) says, in simnet. The suite compiles [Stdlib.luc](../tests/stdlib/Stdlib.luc) and runs it:

- real STX transfers with `stx.transfer`, `stx.transfer_memo` and the `clarity::` form, a burn and a deposit to `contract.self`, with the simnet balances, the events and the three refusal codes of the VM checked after each call;
- the context values against the heights of the simnet before and after three blocks; `contract.of`; calls through a `Trait<I>` parameter, through an alias and through a contract constant;
- `x!` on `some`, `ok`, `none` and `err`, where the abort rolls back the write before it;
- each value method on an empty and a non-empty list, list literals and `[]`;
- seventeen refusals, fifteen of them with their position.

The Rust tests also cover the availability by Clarity version, the reserved roots, the `!` / `!=` ambiguity and the refusal of each special form after `clarity::`.

### Lists

`map`, `filter` and `fold` behave as their hand-written Clarity. The suite compiles [Lists.luc](../tests/lists/Lists.luc) with `--deny-warnings` and runs it in simnet next to [reference.clar](../tests/lists/reference.clar). The 102 steps give the same results, events and balances, and the 58 functions of the two contracts have the same interface, the types inferred by Clarity included. They cover:

- unary and n-ary `map`: an empty list, one element, the declared maximum length, the shortest sequence, list, buffer and string mixed; native functions given by name; effects in the applied function; an applied public function;
- `filter` on a list, a string and a buffer;
- `fold` with an integer, tuple, list, boolean and response accumulator (all-or-nothing STX transfers), and the element-then-accumulator order;
- `as_max_len` reached then exceeded (`none`, an exit by `?? return`, an abort by `!`); brackets on a sequence within and out of bounds, and on a map; `slice` and `replace_at`;
- a chain of `concat` written as one call, on a buffer, a string, a UTF-8 string and a list, against its twin written nested: its operands printed in the order written, and an exit in its last operand.

Then come 24 refusals with their position: incompatible signatures, a function that is not one, a non-literal bound, brackets on a value that is not a sequence. Last, the registry is checked: each of the 122 active functions is given to `map` in the simnet, and Clarinet accepts by name exactly the 43 that the registry marks `"callback": true`, those that the compiler accepts after `clarity::`.

### Natives

Each native written as a method, an operator or a root gives the Clarity primitive it stands for, with the same outcomes. The suite compiles [Natives.luc](../tests/natives/Natives.luc) with `--deny-warnings` and checks its Clarity form by form: one primitive per form, the receiver first; `r.ok()` and `r.err()` as a `match`, `unwrap-err-panic` or `unwrap-err!`; the exit value of `?? return` behind `asserts!` when it is not inert; a chain of `&`, `|` or `^` as one call, `^` alone as `xor`. It then runs the contract in simnet next to [reference.clar](../tests/natives/reference.clar). The 102 steps give the same results and events, and the 48 functions of the two contracts have the same interface. They cover:

- hashes and conversions: the five hashes of a buffer, and of an integer, whose 16-byte little-endian form is checked against Node's SHA-256; the four buffer conversions on 0, 2 and 16 bytes; `to_int` and `to_uint` within and out of range (aborts); `to_ascii` on a number (`"5"`, never `"u5"`), a bool, a standard and a contract principal, a buffer (its hex text) and a UTF-8 string (`err u1` when it is not ASCII); `parse_int` and `parse_uint`, `none` included;
- integers: `sqrt` and `log2` and their aborts; the bitwise operators on a uint and an int, the shifts modulo 128 and their silent overflow, an arithmetic right shift, `**` and its aborts (an overflow, a negative exponent; not for a base of 0 or 1), the compound assignments, and the operands of a chain of `|` evaluated in the order written;
- responses: `r.ok()` and `r.err()` alone, with a default, under `!` (an abort on `ok(…)`) and under `?? return`, whose exit value is evaluated only on `ok(…)`;
- principals: `is_standard` and `destruct` on a testnet, a contract and a mainnet principal; principals built of this network, of another (`error_code` 0), with a bad version or hash (1), with a name or a bad one (2), and the principal of a key; the code hash of the contract, of a standard principal and of an absent contract;
- signatures made by the suite with Node's crypto and @noble/secp256k1: secp256k1, P-256 and Ed25519, a valid one, a wrong digest or message, the key recovered, `err u1` and `err u2` of `recover`, a key decompressed or invalid;
- Bitcoin: the coinbase of the genesis block, its output and txid, a transaction that is not one, an output out of range and a script of 1,025 bytes (`err u1` to `u3`); merkle proofs of one and two transactions, valid and not.

Then come 44 refusals, each at its position: a receiver of the wrong type, a receiver whose type the compiler does not know for `to_ascii`, `r.ok()` and `r.err()` on a value that is not a Result or whose `match` Clarity cannot type, the shorter forms of `r.ok()!` and `r.ok() ?? return e`, and the operators on booleans, a shift by an `int` or by 128 or more, `-x ** 2`, a negative exponent and a constant power that overflows; the arguments, the arity and the members of a root, and a root as a name.

### Storage

Maps, assignments and spreads write what their hand-written Clarity writes. The suite compiles [Storage.luc](../tests/storage/Storage.luc) with `--deny-warnings` and runs it in simnet next to [reference.clar](../tests/storage/reference.clar). The 50 steps give the same results, the same events in the same order and the same balances, and the 29 functions of the two contracts have the same interface, tokens included. They cover:

- `m[k] = v` on a new key, then on a present one; `none` stored in a `Map<K, V?>` (the entry exists and is `none`); the result of `set` (always `true`), of `insert` (`false` and no write on a present key) and of `delete`; the key evaluated before the value;
- the five compound assignments on a `uint` and an `int`, an underflow and an overflow (VM aborts);
- a spread that replaces one field, two fields, a nested field or adds one; a literal typed by the replaced field; the base read before the fields (the write made by a field is lost, as in Clarity); a spread written last whose base replaces a field written, and one whose base is read after a call that writes it (the write is kept);
- a list element replaced by `replace_at`;
- a capped token: zero supply at the start, mint up to the cap, abort beyond it.

[storage/invalid](../tests/storage/invalid) adds 24 refused forms: non-assignable targets, a compound assignment on a map entry, a misplaced spread, old spellings of the supply cap. The type errors of these forms, which Clarinet confirms, are in `tests/typing/invalid`.

### Blocks and encoding

Block reads and encodings give what their hand-written Clarity gives, at the same height. The suite first checks that the properties of the registry ([primitives.json](../src/primitives.json), `properties`) are exactly the 12 that the Clarinet documentation lists for `get-stacks-block-info?`, `get-tenure-info?` and `get-burn-block-info?`. It then compiles [Blocks.luc](../tests/blocks/Blocks.luc) with `--deny-warnings` and runs it in simnet next to [reference.clar](../tests/blocks/reference.clar), after 120 empty blocks. Each call is played on both contracts at the same height, a transaction of each in the same block, with the same results and the same events. The 47 functions of the two contracts have the same interface, and the 19 bounds `N` that Clarinet infers are those the type checker computes (the concordance oracle compares them too). The 85 steps cover:

- block reads: every property of the three families at a past height, at the current height and beyond (`none`); the block reward before and after it matures; the Bitcoin block at the current height (`some`) and the next one (`none`); the field `payout` of `pox_addrs` through the optional; the two clocks of the same block (different); the height written in a transaction, unreadable in it and readable one block later. `miner_spend_winner` is typed and compiled but not run, as the simnet stops on it with an internal error;
- decoding: an order, a list of structs, a list of strings, a `Result`, an optional, the scalars, a nested struct, and the refusals (`none`): remaining bytes, a missing field, an exceeded bound, a wrong type, an empty buffer. A buffer with an extra field decodes into the same order, and an order guarded by the hash of its bytes is filled twice (D1);
- encoding: the encoding of `@stacks/transactions` equals that of Clarity, for values that reach the bound `N` and values below it, and the round trip.

[blocks/invalid](../tests/blocks/invalid) adds 23 refused forms: a property of another family, misspelled or written with backticks; a family without property, without a call or with another number of arguments; a property called; a `Trait<I>` to decode, bare or held in a struct or a type; `from_consensus_buff` without type or with two arguments; the reserved names. The type errors of these forms, which Clarinet confirms, are in `tests/typing/invalid`.

### Asset outflows

Asset blocks let out only what their allocations allow. The suite compiles [Assets.luc](../tests/assets/Assets.luc) and runs it in simnet with a third-party contract, [taker.clar](../tests/assets/taker.clar). Each scenario checks the result, the STX and token balances of the contract, of two accounts and of the third-party contract, the events, and a witness variable that tells which writes survived. The scenarios cover:

- an authorised outgoing transfer, an exceeded allocation (`err(0u)`, the body rolled back), an outflow without allocation (`err(128u)`), `all_assets_unsafe`;
- the result handled by `?`, `?? return` and `match`; the failure of the body through `?`, `require` and `?? return`, in a public and in a private function; the exception of the exit under an exceeded allocation (`x!` included);
- the identities seen in the bodies, the evaluation order of allocations, multiple allocations and the returned index, `"*"`, nested blocks;
- `restrict assets` against a contract that takes more than allowed; `burn` outside a block and from the contract.

Twenty-three refusals are checked, seventeen of them with their position.

### Naming

Names are published as the [naming rule](naming.md) says, and called by those names. The suite builds with `lucidc build` two Lucid contracts, [Vault.luc](../tests/naming/Vault.luc) and [Client.luc](../tests/naming/Client.luc), and a Clarity dependency. In simnet, it calls the functions under their kebab-case name and under the name published by `@name` (`getDepositCount`, whose parameter is called `principal` in the ABI), and reads the variable, the map, the token and the converted fields. It runs three resolved inter-contract calls: to a Lucid contract of the project, to the Clarity dependency (including a function actually named `getRawValue`, called between backticks) and through a trait. It checks, with their position, the diagnostics of an internal collision, a reserved name and an external reference, and the default deployment name.

- [naming/invalid](../tests/naming/invalid) holds 44 refused programs, for each naming rule: an inexact reference, a misspelt call and its close name, a capital letter in a declaration or a reference, acronyms included, the standard library in snake_case, backticks, external names, the form of the three classes of names and of the `contract` label, the `_` prefix, `@name`, native names.
- [naming/valid](../tests/naming/valid) holds four accepted programs (conversion, `@name`, external names, ignored bindings, those of a public and of a readonly function included), compiled with `--deny-warnings` and validated by Clarinet; 32 fragments of their Clarity are checked.

### Type errors

Each type error that the type checker reports, Clarinet reports too. [tests/typing/invalid](../tests/typing/invalid) contains 192 invalid programs, one type error each, with the expected message and position in a comment (`// expected LINE:COLUMN: error: message`), and its dependencies, if any, in a `// --dep NAME=file.clar` line. The suite checks that the type checker refuses each one, without Clarinet. Then, with the type checker silent (`LUCID_TYPER=off`, a variable for the tests that leaves type errors to Clarinet), it checks that Clarinet refuses each program too.

### Warnings

Each warning fires where [Warnings](warnings.md) says, and only there. [tests/warnings](../tests/warnings) holds one file per warning (the files its cases import are in `tests/warnings/shared`): its positive cases, expected at the exact position; its negative cases, which must stay silent; and an `@allow` before a function or before a statement. For each warning, the suite checks the name, the message, the position and the underlined excerpt; the failure under `--deny-warnings`, which writes nothing; then the silence, and the same Clarity, once `@allow(…)` is placed before `contract`. It also checks:

- the `deny_warnings` and `allow` fields of the manifest: an allowed warning no longer blocks, the others still do; an unknown name is refused; a name that silences nothing is not reported; `denyWarnings` is refused with the spelling to write, and nothing is built;
- the errors of `@allow` (an unknown name, a wrong place, an `@allow` without a statement after it), a pointless `@allow` among several (`unused-allow`), and a removed warning name (`non-camel-case`), refused with the reason in `@allow` as in `allow`;
- no warning on a program that the parser refuses; the warnings after the error of a program that the type checker refuses, without the refusal of `--deny-warnings`; no warning on the examples.

For the lints of Clarinet:

- [warnings/clarinet/Placed.luc](../tests/warnings/clarinet/Placed.luc) checks where and how a relayed lint is said: tuple types at their braces, a struct of one field once, a map published with `@name` under its Lucid name, `&&` for `and`, the text of a `clarity` block, an `@allow(clarinet:noop)` before a statement that silences its own lint and not the next, an idle one, and a lint in a constant imported from a file, at its import, with Clarinet's words.
- [warnings/clarinet/Relayed.luc](../tests/warnings/clarinet/Relayed.luc) triggers each lint of Clarinet that a Clarity 7 contract can trigger and that Lucid relays (nine), and the lints that Lucid reports itself or does not relay. The suite checks each warning at its position, once. It then removes the `[linter]` section of the validated project, and checks that Clarinet alone reports the duplicates (`panic`, `unused_binding`, `unused_private_fn`, `unused_const` of an imported constant) and the lints that flag the Clarity of Lucid (`flatten_variadic`, the `noop` of `-x`, `unnecessary_public`).
- Then `--deny-warnings` on relayed lints; `@allow(clarinet:…)` before `contract` and before a function, the closest one used and the other reported by `unused-allow`; the refusals (a lint on a declaration before a statement, any lint before an import, a lint not relayed, an unknown one, in `@allow` and in `allow`); and `allow` of the manifest.

The fixtures of the other warnings justify the lints of Clarinet that are not their subject with an `@allow(clarinet:…)` before `contract`.

### Diagnostics as JSON

The JSON format says exactly what the human format says. `tests/messages.mjs` compiles twice, with `--message-format human` and `json`, each refused program of the `invalid/` folders of the suites (374, before Clarinet) and each file of [tests/warnings](../tests/warnings) (22, with Clarinet). It checks:

- the same exit status and standard output; each line of JSON an object of schema 1 with every field, in their order; its `rendered` texts, one after the other, the human output; the first line of each rebuilt from `file`, `range.start`, `severity`, `name` and `message`;
- the ranges: each lies in its file, its lines and columns agree with its byte offsets, it is empty only at the end of a file and does not start with a space, and the excerpt under the first line shows the line of its start, the range underlined up to the end of that line; the error that `// expected LINE:COLUMN` announces starts there;
- the `origin` of each diagnostic, one of the eleven stages of [Diagnostics as JSON](project.md#diagnostics-as-json): a warning comes from `lint`, or from `clarinet` for a relayed lint, and an error of `lint` is the refusal of `--deny-warnings`; the errors of `tests/typing/invalid` come from the type checker (`types`), and those of the other `invalid/` folders from the syntax, the imports, the names or the lowering, never from the type checker; the warnings of a refused program come after its errors;
- `suggestions` and `related`, which only an error of names has: a suggestion has the range of its diagnostic and says `write` and the name to write, which the message quotes; a related place is a range of its file, whose text the message of the place quotes;
- errors without a position (`file` and `range` null), `--message-format` read before the other arguments, the refusal of `--deny-warnings` after the warnings, an error of a Clarity dependency at the range that Clarinet gives in its `.clar`, an error of the generated contract at its Lucid range, a project built with `lucidc build`, and the Clarity of Token on standard output, the same in both formats;
- one diagnostic of each stage: the command line, the manifest, a refusal of the syntax, of the imports, of the names and of the lowering, a Clarinet that cannot run, `lucidc fmt --check` and `--check` of a published file. Every stage is seen but `format`, a fault of the formatter, which no source is known to cause;
- the problem matcher of the continuous integration, [.github/lucidc-problem-matcher.json](../.github/lucidc-problem-matcher.json), which reads each human first line of the run as its JSON says: file, line, column, severity, name as code, message.

In this edition, 554 diagnostics, 546 of them with a range.

### Recovery after a syntax error

One syntax error does not hide the others ([Error messages](project.md#error-messages)). Each program of [tests/recovery/invalid](../tests/recovery/invalid) holds several errors, which its lines `// expected LINE:COLUMN: error: message` give in their order, and `lucidc check` reports them and nothing else: two functions in error around one that parses, a declaration without its `;`, a function without its `}`, an error on the `@` that starts a declaration, a module, and a lexical error that ends the reading of its file. A project of three contracts, [tests/recovery/invalid/project](../tests/recovery/invalid/project), gives the errors of its first contract, then the error of the module that the two others import, once. It does so with `lucidc check`, with `lucidc build`, which writes nothing, and with `lucidc Alpha.luc --dep`.

The parser also ends on any input. Every `.luc` of the repository, tracked or new and not ignored, gets four seeded mutations (a token deleted twice, a token inserted after another, the text cut after a token). One `lucidc fmt --check` reads them all under `ulimit -v 1000000` and a timeout of two minutes. It must end by itself and write JSON, give each mutation that its parser refuses its syntax errors and nothing else, and never two diagnostics at one position. In this edition, 2,044 mutations of 511 sources, read in 0.1 s, of which 1,100 are refused, 54 of them with several errors. The first error of a file is the one of the parser without recovery: the Rust tests of `src/parser.rs` compare the two on every source of the repository and on seeded mutations of them.

### Formatter

`lucidc fmt` changes only the layout, and only of the files it is given. `tests/format.mjs` runs it on files that it writes in a temporary folder:

- A file that changes is rewritten in place, with its permissions, through a link (the link stays), and no temporary file is left. A formatted file is not written, its modification time unchanged.
- `--check` writes nothing and reports the first line that changes in each file, underlined to its end, then the count, with the exit status 1, in the human format and in JSON. Its output on the first example of [Formatting](formatting.md) is the one the page shows.
- A file that the parser refuses gets the error that `lucidc` gives and stays as it is, while the other files are formatted. `-` formats standard input to standard output.
- Without a file, the project of `lucid.json` or of `--manifest` is formatted: the sources of its contracts and the files they import, transitively; its Clarity dependencies and the other files stay untouched. A manifest that pins another version is refused, and outside a project the error says what to give.
- A folder stands for its `.luc` files at any depth, except those of hidden folders and of `node_modules`, and `--exclude` leaves out a path or a pattern.
- The sources of the repository are formatted: the command of [CONTRIBUTING.md](../CONTRIBUTING.md#verification) passes, and so does `--check` on every `.luc` file that `git ls-files` lists, except those of `tests/*/invalid/`, `corpus/repro/` and the highlighting tests of the editors (`editors/*/test/`), whose comments point at columns. These are named one by one, so that a source in a folder that the command does not name would be noticed.

The rules of the layout are checked by the Rust tests of `src/fmt/`, one test per family of rules, and on every `.luc` of the repository: idempotent, independent of the layout of the source, with the same tokens and comments, and the same Clarity, warnings and errors. The examples of [Formatting](formatting.md) are formatted by `tests/docs.mjs`.

### The tree-sitter grammar

The tree-sitter grammar parses what `lucidc` parses. `npm test --prefix editors/tree-sitter-lucid`, outside `npm test --prefix tests`, tests the grammar of [editors/tree-sitter-lucid](../editors/tree-sitter-lucid/README.md):

- It generates its parser again from `grammar.js`, which the continuous integration then finds unchanged.
- It checks the tree of each construct of the specification (`test/corpus/`, 22 cases with the names of their fields) and the highlighting of each kind of token (`test/highlight/`, 107 assertions).
- `test/repository.mjs` checks every `.luc` of the repository against the parser of `lucidc`. The 419 files that `lucidc fmt -` accepts, those of the editors' tests included, parse without an `ERROR` or `MISSING` node. Of the 82 that it refuses, 35 give such a node, and the 47 others are listed with the rule that the grammar leaves to `lucidc`: the spelling of a name or of `@name`, the shape of a block, a duplicate or an unknown alias, a contract imported by a module. The list is exact.
- `test/precedence.mjs` parses the mixed expressions of `test/precedence.txt` (`a | b ^ c & d`, `a << 1 + 2`, `a ** b ** c`, `~a & b`…) and checks that the grammar groups the operators as the parser of `lucidc`, which checks the same table in its Rust tests, the expressions that it refuses included (`-a ** b`).
- `test/consistency.mjs` checks that its version is that of `Cargo.toml`, that each reserved word of `src/names.rs` is a word of the grammar (except `use`, refused), that each word of the grammar is highlighted, and that the roots highlighted before a member are exactly `ROOTS` of `src/ast.rs`.

### The VS Code extension

The extension speaks to the real language server as VS Code does. `npm test --prefix editors/vscode`, outside `npm test --prefix tests`, tests the extension of [editors/vscode](../editors/vscode/README.md) without starting VS Code:

- 7 tests of node:test. They find the program that `lucid.path` names, the version that has `lucidc lsp`, a program that cannot be started and the real `lucidc` that can. They speak to the real `lucidc lsp` (`target/release/lucidc`, or `LUCIDC`) as the client of the extension does, through vscode-jsonrpc: its capabilities (the hover, the definition, the symbols, the completion and the semantic tokens); the error of a name that names nothing in a document not saved, with the declaration close to it; the warning that replaces it once fixed, with its link and faded; formatting; and its exit with status 0 after `shutdown` and `exit`. They check that the versions of `package.json` and `package-lock.json` are that of `Cargo.toml`. Each reserved word of `src/names.rs` and word of the tree-sitter grammar must be coloured as a word of the language by the TextMate grammar, in a line where the language uses it; each root of `src/ast.rs` (`ROOTS`) as a root before a member; and `principal` stays a type in a signature.
- The TextMate grammar itself: 144 assertions in `test/grammar/*.luc` (`vscode-tmgrammar-test`), among them `state` and `from` coloured as names where they are.
- `tsc` checks the types of the JavaScript of the extension and of its scripts against the API of VS Code 1.91.
- `scripts/icon.mjs --check`: the icon of the package is the one drawn from the logo of the site.

`npm run test:e2e --prefix editors/vscode` starts VS Code itself, with the extension of the folder or the one of a `.vsix` ([The editors](testing.md#the-editors)). In it, [e2e/suite.js](../editors/vscode/e2e/suite.js):

- opens a Lucid file and waits for the error of the real server on a name that names nothing, at its range, with its stage;
- edits the file without saving it, and waits for the warning that replaces the error, faded and linked to its documentation;
- asks the hover of a state variable and its definition, the completion at its place, its semantic token, and a signature help;
- runs *Format Document* and compares the text;
- asks two restarts at once, after which one server runs;
- opens a contract whose import names a constant that the module does not hold, and writes the module on disk, outside the editor: the error goes, as the server has VS Code watch the files.

Once VS Code has exited, no server of that workspace may be left running. The continuous integration runs it on the `.vsix` that it builds.

### The playground

The compiler built for WebAssembly gives what the native compiler gives, Clarinet apart. The module, built by `wasm/build.sh` without the command line, Clarinet, the language server and the network, imports nothing. `tests/wasm.mjs` compiles through it each example of `lucid.json` with the files it imports and the contracts it calls, and each program that the suite of the documentation compiles, with the same files and options. The native compiler runs each one with Clarinet, and the module must give the same diagnostics, those of Clarinet aside; the same Clarity, byte for byte, when Clarinet accepts it, that of `examples/clarity` for the examples; and no contract when a stage of Lucid refuses the program. The module says that its Clarity is not validated (`validated: false`).

### Doc comments in the published Clarity

Doc comments published in the Clarity change nothing but its size and its cost. `tests/emission.mjs` compiles [tests/emission/ClarityCoin.luc](../tests/emission/ClarityCoin.luc), the Clarity Coin of the examples documented, with `--doc-comments none`, `summary` and `full`. `none` gives [examples/clarity/clarity-coin.clar](../examples/clarity/clarity-coin.clar) byte for byte, and `summary` and `full` the two `.clar` files beside the source. The suite deploys the three in simnet and runs the 17 SIP-010 scenarios of `tests/costs.mjs` on each. They give the same results, events and balances, and on each call exactly one runtime unit and one byte of `read_length` more per byte of comment, the other dimensions equal. The suite prints the sizes and the costs ([Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity)):

| Mode | Bytes | Transfer without memo, runtime units | The 17 calls |
|---|---:|---:|---:|
| `none` | 1,344 | 3,770 | — |
| `summary` | 1,743 (+399, +30 %) | 4,169 (+10.6 %) | +6.8 % to +22.5 % |
| `full` | 2,584 (+1,240, +92 %) | 5,010 (+32.9 %) | +21.0 % to +69.9 % |

The suite then:

- compiles, in each mode, a contract with a documented trait, a constant imported with the doc of its file, links, parameters and a private function, whose forms are those of `none`, comments aside;
- refuses 8 lines that cannot be published, at their position, in the modes that publish them only: a character outside printable ASCII, `#[`, `@format-ignore`, in the source and in an imported file;
- builds a project with `doc_comments`, which `lucidc build --check` uses; a wrong value is refused, as is `--doc-comments` with `lucidc build`.

## Documentation

The output shown in the guide is the output of the compiler. The suite of the documentation compiles every Lucid program of README.md, SPEC.md and docs/, and compares it with the Clarity and the diagnostics shown next to it ([Documentation snippets](testing.md#documentation-snippets)). In this edition, the 27 pages hold 84 programs compiled, 7 refused as shown, 56 programs not shown whose diagnostics are, and 3 files; 146 forms of Clarity and 51 blocks of diagnostics are compared exactly, two of them as JSON; 10 examples of [Formatting](formatting.md) are formatted as shown; 11 fragments are not compiled.

Not checked, and counted with their reason: 3 blocks of Clarity after a fragment, 6 errors of the command line or the manifest, 1 error without a position as JSON, and the blocks of commands, grammar, JSON, YAML, TOML, Lua and plain text (39, among them the output of `lucidc build --check`, whose paths are absolute, and the TOML and the YAML of [Deploying on testnet](testnet.md), which `tests/testnet.mjs` checks).

## Coverage matrix

Every primitive of Clarity 7 has a Lucid form, compiled and run. The offline [coverage matrix](coverage-matrix.html) gives the Lucid spelling of each Clarity primitive: search for a primitive, open its row, and compare the forms that were compiled and exercised on the target, Clarity 7.

Clarity 7, the only target, has 148 active entries in the registry ([primitives.json](../src/primitives.json)). 146 have a dedicated Lucid syntax. The 2 others are aliases of an entry that has one (`element-at` and `index-of`, `alias_of` in the registry, shown as such). None needs a qualified `clarity::` form, and none goes through an embedded Clarity block. The 5 historical entries also appear in the matrix. A primitive that accepts several spellings counts only once in these totals.

The 4 entries whose argument is a type or a property name are written with it: `from-consensus-buff?` (the type to decode) as `from_consensus_buff<T>(b)`, and `get-burn-block-info?`, `get-stacks-block-info?` and `get-tenure-info?` (the property read) as `block.burn_info(bh).header_hash`, `block.info(h).time` and `block.tenure_info(h).time`. `to-consensus-buff?` is written `to_consensus_buff(x)`. `slice?` and `replace-at?` have a method besides their qualified form.

The suite checks names and signatures with Clarinet 4.2.0. For the target, Clarity 7 at epoch 4.1, it compiles and deploys three blank projects: the embedded reference Clarity, the Lucid syntax and the qualified forms. Each function that the registry classifies as `"args": "evaluated"` is called there through `clarity::` and then executed; every other entry must be refused by the compiler. Each project runs the same series in simnet, in the same order. When the tested form is missing from a project, the Clarity reference takes its place, so that the state stays comparable.

- The 11 declarations are checked at deployment.
- The 137 functions and keywords have executed examples, each checked against a value or the expected format.
- For the Lucid and qualified variants, results and events are also compared with the reference, except for the absolute value of the simnet timestamp and, in the Lucid project, the code hash of `.service`, written there in Lucid.
- A static inter-contract call and a call through a trait are covered.
- The Clarity emitted for each case holds the primitive tested, or, for the Lucid form of an alias, the entry that the alias names. A tuple written `{ … }`, as the compiler writes it, is read there as the parser of Clarity expands it, `(tuple (k v) …)`.
