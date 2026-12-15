# Migration notes

How to move a project to a newer version of Lucid. Since v0.11, the compiler refuses an abandoned form at each place to change, and its message gives the new one, but for `interface` in v0.16; these notes collect the rules. What each version changed, and why, is in [CHANGELOG.md](../CHANGELOG.md).

## From v0.22 to v0.23

A program written in the spelling of 0.23 compiles to the bytes that 0.22 wrote for it in the old one. Only a supply cap computed in its declaration changes the published Clarity: it becomes a constant. A token is declared with `token`, its kind as its type; the old declaration is refused at its keyword, with the declaration to write. `lucidc` runs Clarinet 4.3.0, as 0.22 did. The other rows accept what 0.22 refused, functions, contracts and traits in a module among them, which change nothing for a program that does not use them; add a command, `lucidc check --fix`; and change what `lucidc import` refuses where it finds Clarinet, and what the import converts into a project. What 0.23 adds is in the [CHANGELOG](../CHANGELOG.md#0230--one-declaration-for-a-token-and-functions-shared-by-a-module).

| v0.22 | v0.23 | See |
|---|---|---|
| `fungible gold: Token(max_supply: 1_000_000);` | `token gold: Fungible<1_000_000>;`, the cap a number or a constant, `Fungible<MAX_SUPPLY>` | [Tokens](storage.md#tokens) |
| `fungible silver: Token;` | `token silver: Fungible;` | [Tokens](storage.md#tokens) |
| `nonfungible badge: Token<uint>;` | `token badge: NonFungible<uint>;` | [Tokens](storage.md#tokens) |
| A supply cap computed in the declaration, `Token(max_supply: 1_000 * DECIMALS)` | A constant, `const MAX_SUPPLY = 1_000 * DECIMALS;` then `Fungible<MAX_SUPPLY>`, which publishes the constant; or the declaration in a `clarity` block, which keeps the bytes | [Tokens](storage.md#tokens) |
| `fungible`, `nonfungible` and `Token`: words of the language | Names; `token` is a word only at the start of a declaration | [Collisions](naming.md#collisions) |
| `lucidc import` of a token whose supply cap is an expression: written in Lucid | Kept in a `clarity` block, its Clarity the same | [Clarity blocks](import.md#clarity-blocks) |
| `lucidc import` of a contract whose Lucid Clarinet refuses: written, then refused by the first `lucidc build` | Refused before anything is written where the import finds Clarinet 4.3.0, at the line of the original in a `clarity` block, at the line of the Lucid elsewhere; without Clarinet, written. `--clarinet PATH` names Clarinet for the import, as for the build | [Checking the import](import.md#checking-the-import) |
| `lucidc import ADDRESS.name --into lucid.json`: one deployed contract | Several, `lucidc import ID… --into lucid.json`, converted together in the order that their calls need, all of them or nothing; as JSON, one object for the whole, with the report of each contract in `imports` | [Converting into a project](import.md#converting-into-a-project) |
| `lucid_playground_import`: `mode` `convert`, `call` or `dependency`, with `id` | Also `into`, with `ids`: deployed contracts converted into the project open at their ids | [On the site](agents.md#on-the-site) |
| `@allow(…)` before a `const`, a `state`, a `map` or a token: refused | Accepted: it silences the warnings of that declaration, its value included | [Silencing a warning](warnings.md#silencing-a-warning) |
| A name declared twice: `` duplicate contract name `position` `` | The same, with the declaration that holds the name and its line: `` …: the function `position` (line 2) already has it; rename the function ``; two structs of one name, `duplicate type name` | [Collisions](naming.md#collisions) |
| A file without `contract`: structs and constants, for other files to import; `fn` refused, `a function belongs to a contract` | Functions too, `fn name(…): T { … }` without a visibility, imported as constants are and copied into each contract that uses them as a private function. A program that imports none publishes the same Clarity | [Functions of a module](imports.md#functions-of-a-module) |
| A file without `contract` that imports a contract or a trait: refused | Accepted: its functions call the contract and take a trait parameter; the copy calls the contract written out, and the contract gets one `use-trait` for the trait | [Calling a contract from a module](imports.md#calling-a-contract-from-a-module) |
| `lucidc check lib/Math.luc`, a file without `contract`: refused, a module being no contract to compile | Checked alone, with the modules that it imports, Clarinet apart; `lucid_check` given a module checks it so too. `lucidc lib/Math.luc` still refuses it | [Checked alone, and in each copy](imports.md#checked-alone-and-in-each-copy) |
| `lucidc doc lib/Math.luc`: refused | The reference of the module, its functions and its constants; as JSON, in the field `modules`, which is empty for a project and a contract | [The reference of a contract](documentation.md#the-reference-of-a-contract) |
| — | `lucidc check --fix`: the suggestions of the diagnostics that are exact written in the sources, a reference under the Lucid name of the declaration that it names | [Fixing what is exact](project.md#fixing-what-is-exact) |
| A suggestion of a diagnostic in JSON: `range` and `replacement` | Also `exact`, `true` for the edit that `lucidc check --fix` writes. `schema` stays `1` | [Diagnostics as JSON](project.md#diagnostics-as-json) |
| `"$schema"` in `lucid.json`: refused, `` unknown field `$schema` `` | Read and ignored: the address of the JSON Schema of the manifest, for an editor | [The manifest](project.md#the-manifest) |
| The VS Code extension on `lucid.json`: nothing | The keys and the warnings of `allow` completed, an unknown key and a value of the wrong form marked, with the schema of the manifest | [VS Code](editors.md#vs-code) |

A project pinned to 0.22.0 keeps its published Clarity, but for a supply cap computed in its declaration. To move it: pin `"lucidc": "0.23.0"`, write each token declaration as the compiler asks at its keyword, a computed cap as a constant or in a `clarity` block, review the differences with `lucidc build --check` (none, or the constant of a computed cap), then rewrite with `lucidc build`. Clarinet and the Clarinet SDK stay 4.3.0. The VS Code extension 0.23 goes with `lucidc` 0.23, which it holds on macOS and Linux ([VS Code](editors.md#vs-code)).

## From v0.21 to v0.22

The published Clarity does not change, so that a contract deployed from 0.21 recompiles byte for byte with 0.22, and no program that 0.21 built is refused: an empty element given to `replace_at`, which 0.22 refuses, was refused by Clarinet. `lucidc` runs Clarinet 4.3.0 and no other version. The rows accept what 0.21 refused, add to what the commands write, or change what `lucidc import` writes and refuses. What 0.22 adds, `lucidc own`, `lucidc docs` and `lucidc mcp` among it, is in the [CHANGELOG](../CHANGELOG.md#0220--installing-lucid-and-a-contract-made-yours).

| v0.21 | v0.22 | See |
|---|---|---|
| Clarinet 4.2.0, any other version refused: `this edition of the compiler targets Clarinet 4.2.0` | Clarinet 4.3.0, any other version refused | [Clarinet](getting-started.md#clarinet) |
| `replace_at` on a buffer or a string given an empty element, `0x`, `""` or `u""`: refused by Clarinet, `expecting expression of type '(buff 1)', found '(buff 0)'` | Refused at the element, with the code `empty-element` | [Reading an element](lists.md#reading-an-element) |
| A public or readonly function named as Clarity 7 reserves and an earlier version did not, `stx_account` for example: refused | Accepted to implement the method of that name of a trait defined in that version, which the contract implements; refused otherwise | [Collisions](naming.md#collisions) |
| The three functions that the boot contract `costs-4` publishes with Clarinet 4.3.0, `` costs_4.`cost_restrict_assets`(1) `` among them: refused, absent from the contract | Compiled | [The contracts that Clarinet provides](imports.md#the-contracts-that-clarinet-provides) |
| An invalid deployment name, refused without its reason: `` invalid deployment name `x` `` | Refused with its reason, `a contract name has at most 40 bytes, and this one has 41`, or the letter that it must start with, or the characters that it may hold; a name that the label gives, at the label | [Deployment name](naming.md#deployment-name) |
| A diagnostic in JSON: no `url` | `url` after `code`: the address of the section that describes a warning or an error with a code, `null` for any other error. `schema` stays `1` | [Diagnostics as JSON](project.md#diagnostics-as-json) |
| `lucidc test` with a seed: the failure that it finds, called from an account of the simnet | The same failure, perhaps from another account: the Clarinet SDK 4.3.0 gives the accounts in another order, from which Rendezvous draws the sender | [Running them](properties.md#running-them) |
| `lucidc import ADDRESS.name` into a new project: the address of the original's deployer written as the original writes it | The same, each place marked with a `// lucidc import:` line, a note of kind `address` in the report and a line of the output; at its id (`--into`), nothing marked | [Importing a deployed contract](import.md#importing-a-deployed-contract) |
| `lucidc import` on what Clarity 7 refuses of the Clarity that the original's version admitted: refused for `arity`, `default-fields` and `propagation-always-ok`, written otherwise in a `clarity` block that Clarinet refuses at the build | Refused at its line for `tuple-fields`, `fold-initial`, `empty-element` and `map-set`, `map-insert`, `map-get?`, `map-delete` or `var-set` given more arguments, too; a function of a Clarity 1 contract that implements a trait of Clarity 1 under a name that Clarity 7 reserves converted | [Refusals](import.md#refusals) |
| — | `lucidc own ID…`: a copy of a contract that the project holds at an id made the project's own, deployed from its address | [Making a contract yours](import.md#making-a-contract-yours) |
| — | `lucidc docs search` and `lucidc docs read`: the documentation of this version of the compiler | [Searching the documentation](project.md#searching-the-documentation) |
| — | `lucidc mcp`: the tools of an agent, on its standard input and output | [Agents](agents.md) |
| `lucidc new`: `lucid.json`, the sources, a README and a `.gitignore` | Also an `AGENTS.md`, for an agent | [In a project](agents.md#in-a-project) |
| The VS Code extension runs the `lucidc` of `lucid.path`, by default `lucidc` in the `PATH` | On macOS and Linux, it holds the `lucidc` of its version. It runs the one of `lucid.path` when the setting is set, by default empty, then the one it holds, then the one of the `PATH` | [VS Code](editors.md#vs-code) |

A project pinned to 0.21.0 keeps its published Clarity. To move it: install Clarinet 4.3.0, pin `"lucidc": "0.22.0"`, review the differences with `lucidc build --check` (none), then rewrite with `lucidc build`. A project tested with `lucidc test` installs the Clarinet SDK 4.3.0 beside Rendezvous, `@stacks/clarinet-sdk@4.3.0` ([Running them](properties.md#running-them)), and a test of Vitest takes the same version ([Testing a project](guide-testing.md)). The VS Code extension 0.22 goes with `lucidc` 0.22, which it holds on macOS and Linux; a `lucid.path` set to `lucidc` in the settings keeps the one of the `PATH` ([VS Code](editors.md#vs-code)).

## From v0.20 to v0.21

The language does not change, nor does the published Clarity, so that a contract deployed from 0.20 recompiles byte for byte with 0.21, and no program that 0.20 accepted is refused; one may get a `doc-errors` warning that 0.20 did not give, which `deny_warnings` makes an error (below). The rows add two commands, and change what `lucidc verify` says of a conversion, the words of a difference of interface, the hover, what an error constant imported through a chain is to the doc comments, and where the playground opens the documentation. What 0.21 adds, `lucidc doc` and `lucidc abi diff` among it, is in the [CHANGELOG](../CHANGELOG.md#0210--what-a-contract-does).

| v0.20 | v0.21 | See |
|---|---|---|
| — | `lucidc doc`: the reference of the contracts of the project, their functions with the errors they return and the catalogue of their errors by value, in Markdown, or as JSON with `--message-format json` | [The reference of a contract](documentation.md#the-reference-of-a-contract) |
| — | `lucidc abi diff OLD NEW`: each change of the interface `breaking` or `compatible`, the verdict its exit status, `same` 0, `compatible` 3, `breaking` 2 | [Comparing two interfaces](project.md#comparing-two-interfaces) |
| `lucidc verify ADDRESS.name` on a contract converted by `lucidc import` from that id: its bytes compared, `different`, exit status 2 | Its interface compared, each constant under the name that the import gave it: `converted`, exit status 4, or `different`, 2, once an edit changes the interface, with each change and its class. The JSON gains `converted` and `interface_changes`, and `first_difference` is `null` for a conversion | [Verifying a deployed contract](project.md#verifying-a-deployed-contract) |
| The words of the interface's differences: a constant that one side lacks called a variable by the check of `lucidc import`; an item that is a variable on the node and a constant in the project called a constant by `lucidc verify` | A constant; a variable | [Comparing two interfaces](project.md#comparing-two-interfaces) |
| The hover of the language server: the `///` lines of a doc comment as written | The doc comment read: its summary, its details, the text of each `@param` as a list, each link as code; for a function, the errors it returns with their values; for an error constant, its value and the public and read-only functions that return it | [The language server](editors.md#the-language-server) |
| An error constant imported alone whose value names a constant of its file, `const ERR_X = ERR_BASE;`: not an error constant for the doc comments. `@error ERR_X` warned by `doc-reference`, `` `@error ERR_X` names a constant that is not an error `` | An error constant: no warning, and among the errors of the function that returns it, so that `doc-errors` flags a doc that lists that function's errors without it | [`doc-errors`](warnings.md#doc-errors) |
| The links of the playground to the documentation: in the same tab | In a new tab, the page kept; the header and the footer of the site still in the same tab | [The playground](getting-started.md#the-playground) |

A project pinned to 0.20.0 keeps its published Clarity. To move it: pin `"lucidc": "0.21.0"`, review the differences with `lucidc build --check` (none), then rewrite with `lucidc build`; under `deny_warnings`, first add the `@error` that `doc-errors` asks for, if any. A script that reads the exit status of `lucidc verify` on a conversion gets 4 where it got 2. The VS Code extension 0.21 goes with `lucidc` 0.21 ([Editors](editors.md)).

## From v0.19 to v0.20

The published Clarity does not change, so that a contract deployed from 0.19 recompiles byte for byte with 0.20, and no program that 0.19 accepted is refused: the rows accept what 0.19 refused, or add to what the commands write. `test`, `property`, `invariant`, `assume`, `assert` and `called` are words only in a test file, where `test` opens it, `property` and `invariant` start a declaration, `assume(c);` and `assert(c);` are statements of a property and `called(f)` is read in an invariant: a function, a variable, a map, a parameter, a binding or a field named so stays a name. What 0.20 adds, test files and `lucidc test` among it, is in the [CHANGELOG](../CHANGELOG.md#0200--testing-a-project-properties-and-invariants-in-lucid).

| v0.19 | v0.20 | See |
|---|---|---|
| `"tests"` in an entry of `contracts`: refused, ``unknown field `tests` `` | The test files of the contract, `"tests": ["src/Vault.test.luc"]`: `lucidc build` writes their forms after the contract in its copy under `build/`, never in `out_dir`, and `lucidc test` runs them with Rendezvous 1.2.0 | [Properties and invariants](properties.md) |
| A function named like a keyword of a Clarity type, `optional`, `response`, `buff`, `string_ascii` or `string_utf8`, or published so by `@name`, `uint`, `int`, `bool` or `principal`, that reads a value annotated with that type: refused by Clarinet, `Lucid annotation: detected interdependent functions (…)` | Accepted | [Typing rules](../SPEC.md#typing-rules) |
| A diagnostic in JSON: no `code` | `code` after `name`: the name of a warning, the code of an error that has one, `arity` for example, `null` for the others. `schema` stays `1`, and the human format does not change | [Diagnostics as JSON](project.md#diagnostics-as-json) |
| `lucidc new`, the templates `token` and `marketplace`: Clarity Coin, `src/ClarityCoin.luc`, without tests | Also `src/ClarityCoin.test.luc`, the properties and the invariant of Clarity Coin, in the `tests` of `clarity-coin`; the README says how to install Rendezvous | [Starting a project](project.md#starting-a-project) |

A project pinned to 0.19.0 keeps its published Clarity. To move it: pin `"lucidc": "0.20.0"`, review the differences with `lucidc build --check` (none), then rewrite with `lucidc build`. To test a contract with properties and invariants, attach a test file to it with `"tests"` and install Rendezvous 1.2.0 beside `lucid.json` ([Running them](properties.md#running-them)); a contract with a test file cannot declare the Clarity names that Rendezvous reads, `context`, `update-context`, a private `test-…`, a read-only `invariant-…` or `can-test-…`, so rename them first ([Names that Rendezvous reads](properties.md#names-that-rendezvous-reads)). The VS Code extension 0.20 goes with `lucidc` 0.20 ([Editors](editors.md)).

## From v0.18 to v0.19

The language does not change, and no program that 0.18 accepted is refused. **The published Clarity changes, never what it does**: the `if`s of the first four rows are published as the `and` or the `or` that hand-written Clarity writes, which evaluates the test, runs a block or a branch only where the `if` runs it, aborts as it does and gives the same value, but for the value of a statement, which is never read; each costs less to run. **A contract deployed from 0.18 that holds one of them no longer recompiles byte for byte with 0.19**: to compare it with its source, compile it with 0.18.0, the version that its project pins; `lucidc verify` with 0.19 calls it `different`. The other rows change what `lucidc import` writes. What 0.19 adds is in the [CHANGELOG](../CHANGELOG.md#0190--the-idioms-of-and-imported-and-published).

| v0.18 | v0.19 | See |
|---|---|---|
| A statement `if c { … }` without `else`: `(if c (begin … true) true)`, `(if c (var-set x v) true)` for a block of one assignment, `require` or `m.set`; `if a && b { … }`: `(if (and a b) … true)` | `(and c (begin … true))`, `(and c (var-set x v))`; `(and a b …)` | [Statements in branches](control-flow.md#statements-in-branches) |
| `if c { } else { … }`: `(if c true …)`; an `else if d { … }` without `else`: `(if d … true)` in the `else` of the `if` before it | `(or c …)`; `(and d …)` | [Statements in branches](control-flow.md#statements-in-branches) |
| A statement `if c { x?; }` where `x?` is a `bool`: `(if c (try! x) true)` | `(and c (try! x))`. For another type, `(if c (try! x) k)` as before | [Statements in branches](control-flow.md#statements-in-branches) |
| An `if` of type `bool` whose `else` is `false`, or whose first branch is `true`: `(if c a false)`, `(if c true b)`; `if c { true } else { false }`: `(if c true false)`; `if c { x = v; true } else { false }`: `(if c (begin (var-set x v) true) false)` | `(and c a)`, `(or c b)`; `c`; `(and c (var-set x v))` | [`if` and `else`](control-flow.md#if-and-else) |
| `lucidc import`: an `and` whose last operand holds an assignment, an assertion, a `begin` or a `let`; `(asserts! (var-set x v) e)` and `(if (var-set x v) a b)`; an `unwrap!` whose exit value is more than a literal or a name: kept in `clarity` blocks | An `if` statement or an `if` read, which compiles back to the `and`; `x = v;` under a `// lucidc import:` line, unless what never runs is all that gives the function its type; `let value = x; let exit_value = e; value ?? return exit_value;` | [What the Lucid keeps](import.md#what-the-lucid-keeps) |
| `lucidc import`: a constant with a separator and a word in mixed case, `T_xyBAR`: split at each change of case, `T_XY_BAR` | Uppercased whole, each `-` written `_`: `T_XYBAR` | [What the Lucid keeps](import.md#what-the-lucid-keeps) |
| `lucidc import` of a contract that a contract it names calls back: the build fetches the original from Hiro's API | The original among the dependencies, at the height that published it: the build needs no network | [Importing a deployed contract](import.md#importing-a-deployed-contract) |
| `lucidc import` of a trait of Clarity 1 that declares a method twice: a `clarity` block that Clarity 7 refuses | The method once, with its last declaration, under a `// lucidc import:` line | [Migrations](import.md#migrations) |
| `lucidc import --into` of a deployed dependency: its Lucid in `src/`, `src/Vault2.luc` when `src/Vault.luc` is taken | In `deps/`, with the other contracts that the project calls without owning them: `deps/Vault.luc` | [Converting into a project](import.md#converting-into-a-project) |

A project pinned to 0.18.0 keeps its published Clarity. To move it: pin `"lucidc": "0.19.0"`, review the differences with `lucidc build --check`, which stands at the first `if` that changes in each published file, then rewrite with `lucidc build`. A project imported with 0.18 keeps its Lucid; `lucidc import` run again writes what the last five rows give. The VS Code extension 0.19 goes with `lucidc` 0.19 ([Editors](editors.md)).

## From v0.17 to v0.18

The published Clarity does not change, and no program that 0.17 accepted is refused: the rows accept what 0.17 refused, or change what `lucidc import` writes and what the check of `lucidc build` does. `init` is a word only at the start of a declaration and before `{`: a function, a parameter or a binding named `init` stays a name. What 0.18 adds, `init { … }` among it, is in the [CHANGELOG](../CHANGELOG.md#0180--code-at-deployment-as-contract-read-offline-validation).

| v0.17 | v0.18 | See |
|---|---|---|
| A body of `as contract` or `restrict assets` that ends with a response: refused | Accepted: the block is a `Result<Result<T, E>, uint>`. To propagate the error, end the body with `?`, as before | [The end of the body](assets.md#the-end-of-the-body) |
| `lucidc import`: code run at deployment kept in `clarity` blocks, an `as-contract` whose response is read refused | One `init { … }`, unless a value declared after that code reads the state; `as contract with all_assets_unsafe { … }!`; `definitions.init` in the JSON | [Code run at deployment](import.md#code-run-at-deployment) |
| The check of `lucidc build`: the deployers of the dependencies hold no STX, and Clarinet orders the dependencies | They hold 100,000,000 STX, and the dependencies come in the order of their `publish_height`; the playground's check and run panel fund them too | [Building](project.md#building) |
| The plan of the generation, `deployments/default.simnet-plan.yaml`: the one that Clarinet computes | The plan of the check, its deployers funded and its dependencies in that order: `clarinet console -d` deploys it, where without `-d` Clarinet computes its own | [Building](project.md#building) |
| A dependency that does not deploy in that check: `Clarinet refuses the deployment without an error`, with possible causes | Named at its file: ``the dependency `SP….name` does not deploy in the chain of the check: …`` | [Building](project.md#building) |

A project pinned to 0.17.0 keeps its published Clarity. To move it: pin `"lucidc": "0.18.0"`, review the differences with `lucidc build --check` (none), then rewrite with `lucidc build`. Code run at deployment can then move from a `clarity` block into `init`, unless a constant or a variable declared after it reads what it writes: `init` runs after every declaration, and a deployment that it stops is reported at `init` ([Code run at deployment](contracts.md#code-run-at-deployment)). The VS Code extension 0.18 goes with `lucidc` 0.18 ([Editors](editors.md)).

## From v0.16 to v0.17

The published Clarity does not change. Two things that 0.16 accepted are refused or reported; the other rows refuse the same programs at another place, or accept what 0.16 refused. What 0.17 adds, `lucidc import` and `lucidc verify` among it, is in the [CHANGELOG](../CHANGELOG.md#0170--the-mainnet-in-lucid).

| v0.16 | v0.17 | See |
|---|---|---|
| A name of another contract in mixed case, between backticks: ``.`zvstBTC` ``, ``.legacy_oracle.`getRawValue`()`` | Written as that contract publishes it, without backticks, which are refused: `.zvstBTC`, `.legacy_oracle.getRawValue()` | [Names of other contracts](naming.md#names-of-other-contracts) |
| `@allow(unused-binding)` before a binding read only in a tuple of a `clarity` block | The binding is read, so `unused-allow` reports the `@allow`: remove it | [`unused-allow`](warnings.md#unused-allow) |
| A field in capitals, `{ MASK: uint }`: refused | Accepted, written as published, read `x.MASK` | [Constants and type names](naming.md#constants-and-type-names) |
| A name whose Clarity spelling starts with `u` and a digit, `u2_share`: refused by Clarinet | Refused by lucidc where it is declared | [Names in snake_case](naming.md#names-in-snake_case) |
| A `Trait<I>` value where a `principal` is declared: refused by Clarinet | Refused by the type checker at the value: write `contract.of(t)` | [A trait as a parameter](imports.md#a-trait-as-a-parameter) |
| `x??` without a default value: `` expected an expression `` | Refused at the operator; two propagations are written `(x?)?` | [Passing an error on](errors.md#passing-an-error-on) |

A project pinned to 0.16.0 keeps its published Clarity. To move it: remove the backticks around the names of other contracts and the `@allow(unused-binding)` that `unused-allow` reports, pin `"lucidc": "0.17.0"`, review the differences with `lucidc build --check` (none), then rewrite with `lucidc build`. The VS Code extension 0.17 goes with `lucidc` 0.17 ([Editors](editors.md)).

## From v0.15 to v0.16

A trait is declared with `trait`. The published Clarity does not change. Two things that 0.15 accepted are refused; the other rows refuse the same programs at another place ([CHANGELOG](../CHANGELOG.md#0160--the-playground-as-a-project)).

| v0.15 | v0.16 | See |
|---|---|---|
| `interface feed { … }` | `trait feed { … }`. 0.16 refuses `interface` as `` unknown declaration `interface` ``, without naming `trait` | [Traits](imports.md#traits) |
| `trait` as a name: a parameter, a binding, a field | Refused, since `trait` is a keyword: rename it; before a parameter, `@name("trait")` keeps the published name | [Collisions](naming.md#collisions) |
| An error of `lucid.json`, without a position | At the key or the value that it is about, `lucid.json:LINE:COLUMN` | [Error messages](project.md#error-messages) |
| A Clarity dependency that the project lacks, refused by Clarinet | Refused before Clarinet, at its `source` in `lucid.json` | [Dependencies](project.md#dependencies) |
| A recursion, refused by Clarinet at the start of the contract | Refused by the type checker at the call that closes the cycle | [Recursion](contracts.md#recursion) |

A project pinned to 0.15.0 keeps its published Clarity. To move it: rename `interface` to `trait`, and any name `trait`, pin `"lucidc": "0.16.0"`, review the differences with `lucidc build --check` (none, unless a renamed `trait` is published), then rewrite with `lucidc build`. The VS Code extension 0.16 goes with `lucidc` 0.16 ([Editors](editors.md)).

## From v0.14 to v0.15

v0.15 gives the compiler the types of the contracts a project calls without their source, and adds what helps to start: `lucidc new`, `lucidc deps`, the guides, the site and the playground. The language does not change. Three things that 0.14 accepted are refused or reported, and one rule of 0.14 reaches more calls, never changing what the Clarity does ([CHANGELOG](../CHANGELOG.md#0150--contracts-without-source-adoption)).

| v0.14 | v0.15 | See |
|---|---|---|
| A boot contract (`SP000000000000000000002Q6VF78.pox-5`…), an sBTC contract that Clarinet embeds, or a SIP trait, declared in `dependencies` or by `--dep` | Refused: `` `…` is known to the compiler, and Clarinet provides it: remove it from the dependencies `` (for a SIP trait, `and the compiler gives Clarinet its source`). Remove it: a source imports it by its identifier, with nothing to declare | [The contracts that Clarinet provides](imports.md#the-contracts-that-clarinet-provides), [Dependencies](project.md#dependencies) |
| The `.json` beside the `.clar` of a dependency, read for its epoch and its version only | When it holds `functions`, it is the contract's interface: its types are read, and an interface that does not match the source beside it, or a type that Clarinet does not write, is refused | [Dependencies](project.md#dependencies) |
| `x!` reported by `unwrap-panic` whatever its type | Silent when the error type of `x` is `none`, the result of a function that returns no `err`: an `@allow(unwrap-panic)` there silences nothing, and `unused-allow` reports it. Remove it | [`unwrap-panic`](warnings.md#unwrap-panic), [`unused-allow`](warnings.md#unused-allow) |
| A statement `if` whose one branch is `x?;` alone, on a call of a boot or sBTC contract: `(if c (begin (try! x) true) true)`, its type unknown | `(if c (try! x) k)`, `k` the constant of the type of `x?`, now that the compiler knows the type of the call, as 0.14 already wrote it for the other calls: the same results, events and errors | [Statements in branches](control-flow.md#statements-in-branches) |

A project pinned to 0.14.0 keeps its published Clarity. To move it: remove the contracts that the compiler knows from its dependencies, pin `"lucidc": "0.15.0"`, review the differences with `lucidc build --check` (only the sites of the last row change), then rewrite with `lucidc build`. The VS Code extension 0.15 goes with `lucidc` 0.15 ([Editors](editors.md)).

## From v0.13 to v0.14

v0.14 is for the editor: the language server `lucidc lsp` and the VS Code extension « Lucid for Stacks » are new, and the language changes little. Nothing that 0.13 accepted is refused but `` `from` `` and `` `state` `` between backticks, and two rules change the published Clarity, never what it does ([CHANGELOG](../CHANGELOG.md#0140--editor)).

| v0.13 | v0.14 | See |
|---|---|---|
| `` `from` ``, `` `state` ``, written between backticks to name a field, a parameter or a binding | Refused: they are names where no declaration or import expects them; write `from`, `state` | [Constants and type names](naming.md#constants-and-type-names) |
| A statement `if` whose one branch is `x?;` alone: `(if c (begin (try! x) true) true)` | `(if c (try! x) k)`, `k` the constant of the type of `x?` (`true`, `u0`, `0`, `none`): the same results, events and errors | [Statements in branches](control-flow.md#statements-in-branches) |
| `xs.concat(ys).concat(f(x))`: nested when the last operand was not inert | One call, `(concat xs ys (f x))`, whatever the operands: `concat` cannot fail once Clarity accepts it | [Methods of values](stdlib.md#methods-of-values) |
| `clarity::sha256(x)`, `clarity::bit-and(a, b)`… for 42 primitives | Still accepted; each has a Lucid form: `x.sha256()`, `a & b`, `secp256k1.verify(…)` | [Hashes, conversions, integers and principals](stdlib.md#hashes-conversions-integers-and-principals), [Bitwise operators and powers](stdlib.md#bitwise-operators-and-powers) |
| An error of names with the origin `lowering`, `suggestions` and `related` empty | The origin `names`, the close name in `suggestions` and its declaration in `related`; the schema stays 1 | [Diagnostics as JSON](project.md#diagnostics-as-json) |
| `lucidc build` keeps every generation in `build/<epoch>/` | It keeps the active one and the previous one, and removes the others | [Build outputs](project.md#build-outputs) |
| No editor support but the diagnostics as JSON | The language server `lucidc lsp`, and the VS Code extension « Lucid for Stacks » as its client: `lucid.path` names `lucidc` (0.14 or later), `lucid.clarinetOnSave` runs Clarinet on save | [Editors](editors.md) |

A project pinned to 0.13.0 keeps its published Clarity. To move it: pin `"lucidc": "0.14.0"`, review the differences with `lucidc build --check` (only the sites above change), then rewrite with `lucidc build`. For the editor, install the `.vsix` of the extension, or configure Neovim or Helix to start `lucidc lsp` ([Editors](editors.md)).

## From v0.12 to v0.13

Step 13a changes no form of the language. It changes the published Clarity, never what it does: each change gives the same results, events, balances and interface, measured in simnet on the corpus, the examples and every program of the test suites. **A contract deployed from 0.12 no longer recompiles byte for byte with 0.13**: to compare a deployed contract with its source, compile it with the version that produced it. Since step 13b, a project pins the exact version of the compiler that builds it, `"lucidc": "0.13.0"` in `lucid.json`, which any other version refuses, and `lucidc build --check` checks that its published Clarity (`"out_dir"`) is the Clarity compiled now ([Checking the published Clarity](project.md#checking-the-published-clarity)).

| v0.12 | v0.13 | Section |
|---|---|---|
| A `clarity` block whose tuples `{ … }` nest beyond the 134 levels of the parser of Clarity, which counts a tuple two levels, while the compiler counted it one against 132: refused by Clarinet (`AST has too deep of an expression nesting`) | Refused by the compiler, at the position of the brace too deep. Nothing that Clarinet accepts is refused | [Depth](control-flow.md#depth-of-the-produced-clarity) |
| A tuple published `(tuple (a x) (b y))`, as a value and as a type | `{ a: x, b: y }`, on one line, spaced as `clarinet format` writes it (`{ owner: who }` for one field): the same program for Clarity, whose parser expands the braces into the list, 5 bytes shorter. A relayed `clarinet:unnecessary_tuple` quotes the braces, at their column. A `clarity` block keeps what it writes | [Translation](../SPEC.md#5-ast-and-translation) |
| Nested `let`s, one per binding: `(let ((a x)) (let ((b y)) …))` | One `let` for consecutive bindings, `(let ((a x) (b y)) …)`, one binding per line aligned under the first: Clarity 7 binds in order, so evaluations, exits and names are the same. A statement between two bindings keeps them apart. The lines and columns below move in the Clarity (VM errors, relayed lints) | [Translation](../SPEC.md#5-ast-and-translation) |
| A statement block of one `require`, guard or assignment: `(match o c (begin (asserts! d e) true) true)`, `(if c (begin (var-set x v) true) true)`; a body `{ x = v; return true; }`: `(begin (var-set x v) true)` | That form alone: `(match o c (asserts! d e) true)`, `(if c (var-set x v) true)`, `(var-set x v)`, as hand-written Clarity writes it. Each is `true` whenever it returns, so the branch keeps its value; one list less of depth | [Control flow](control-flow.md) |
| `x ?? d`: `(match x lucid-opt-0 lucid-opt-0 d)` | `(default-to d x)` when `d` has no effect (a literal, a constant, a parameter, a `state`, a map read…); any other `d` keeps the `match`, which evaluates it for `none` only. The generated names `lucid-…-N` are numbered without gaps, so the names after a `default-to` change. `??` on a value that is always `none` stays refused | [Errors](errors.md) |
| `a && b && c` as `(and (and a b) c)`, `a + b + c` as `(+ (+ a b) c)` | `(and a b c)` always; `(+ a b c)` when `c` has no effect (a name, a constant, a read), and likewise `-`, `*`, `/` and `concat`. Any other `c` keeps the nesting, where `a + b` is checked before `c` runs | [Translation](../SPEC.md#5-ast-and-translation) |
| A function whose deepest point is a tuple at 131 or 132 nested lists (the tuple and its pairs 133 or 134): refused by the compiler, as by Clarity | Published: the braces count one level for the checker of Clarity and two for its parser, which allows 134 | [Depth](control-flow.md#depth-of-the-produced-clarity) |

Step 13b changes no produced Clarity. Two changes can matter to a project or a script that reads the output of the compiler:

| v0.12 | v0.13 | Section |
|---|---|---|
| A relayed lint of Clarinet inside a function reported at the name of the function, with Clarinet's message and its place in the generated contract: `` warning[clarinet:noop]: adding zero has no effect (generated contract `lint`, line 4, column 3: `(+ x u0)`) `` | At the Lucid expression, in Lucid terms: `` warning[clarinet:noop]: `x + 0`: adding zero has no effect; write `x` ``; the lints on a declaration keep their place, with Lucid names (`` map `entries` is never used `` for a map published as `ledger`). The names `clarinet:<lint>` do not change | [Lints of Clarinet](warnings.md#lints-of-clarinet) |
| `@allow(clarinet:noop)` before a statement: refused | Accepted for a lint placed at an expression, which it silences in that statement; still refused for a lint on a declaration and before an import | [Lints of Clarinet](warnings.md#lints-of-clarinet) |

Step 13b also adds two optional fields to `lucid.json`, which change nothing for a manifest without them: `"out_dir"`, the folder where `lucidc build` writes the Clarity to publish and that `lucidc build --check` compares, and `"lucidc"`, the exact version of the compiler. To keep a published contract reproducible, pin the version that compiled it: a project built with 0.12 is rebuilt byte for byte by 0.12.0 only, a project built with 0.13 by 0.13.0 only (`"lucidc": "0.13.0"`). Between two releases, `lucidc --version` prints a pre-release, such as `0.14.0-dev` during the development of 0.14, which a project pinned to a release refuses.

The first line of each diagnostic keeps its form, `file:line:column: error: message`, so that a script or a problem matcher that reads it reads the same; since 13b, every error with a position adds the line of its source with its range underlined, as type errors and warnings already did, and `--message-format json` gives each diagnostic as one JSON object, with its range and the stage that produced it, `origin` ([Diagnostics as JSON](project.md#diagnostics-as-json)). A script that reads the human output past the first line of a diagnostic expects two more lines.

Step 13c adds the formatter, `lucidc fmt`, which nothing requires: a project formats its sources with it, or not, and its Clarity is the same either way ([Formatting](formatting.md)). One form is added, and the published Clarity changes its layout in one place:

| v0.12 | v0.13 | Section |
|---|---|---|
| `f(a, b,)`, `fn f(a: uint,)`, `require(c, e,)`, `@allow(a,)`: refused | Accepted: every list that a parenthesis, a bracket or a brace closes can end with a comma, which `lucidc fmt` writes in each list it breaks over several lines. The Clarity is the same | [Trailing commas](contracts.md#trailing-commas) |
| A `match` of the published Clarity on one line whatever its branches, a branch over several lines starting in the middle of a line | Each item after the subject on its own line when they do not all fit on one, as an `if` does: whitespace only, the same tokens | [Control flow](control-flow.md#where-return-can-end-a-block) |

Step 13d reads `///` comments as doc comments. The Clarity does not change unless a project asks for its doc comments to be published; the warnings can stop a build under `--deny-warnings`:

| v0.12 | v0.13 | Section |
|---|---|---|
| A line comment of three slashes, `/// text`: an ordinary comment | A doc comment, attached to the declaration that follows it. Where it documents nothing (in a function body, before an import or a parameter, at the end of a block), warning `unused-doc`: write `//`. `////` and `/* … */` stay ordinary comments | [Documenting a contract](documentation.md) |
| `@notice`, `@dev`, `@return`, `@desc`, `@params`… in a `///` comment | Warning `doc-tag`, with the form Lucid reads: the summary as the first paragraph, `@param name text` and `@error ERR_X [text]`, the reason of an error written once, in the doc of its constant | [Tags](documentation.md#tags-param-and-error) |
| A word between brackets in a `///` comment, `[mint]` | A link, which must name a declaration, a parameter or a member: warning `doc-reference` otherwise, as for a `@param` or an `@error` that names nothing. Write `\[word\]` for brackets that are no link | [Links](documentation.md#links) |
| — | Once the doc of a function lists one `@error`, the list is checked against the error constants that the function returns: warning `doc-errors` for a constant it leaves out, and for one it lists but the function never returns | [The errors a function returns](documentation.md#the-errors-a-function-returns) |
| — | `"doc_comments": "summary"` or `"full"` in `lucid.json`, `--doc-comments` for a contract compiled alone: the doc comments copied into the published Clarity as `;;` lines, which each call pays for, byte for byte. A line that cannot be published (a character outside printable ASCII, a line that Clarinet would read as a directive) is an error, in the modes that publish it. The default, `"none"`, publishes the same Clarity as without doc comments | [Doc comments in the published Clarity](documentation.md#doc-comments-in-the-published-clarity) |

To move a project: compile it with 0.13.0 and review the warnings, among them the relayed lints placed at their expression; review the differences of its published Clarity with `lucidc build --check`, then rewrite it with `lucidc build` and pin `"lucidc": "0.13.0"`; optionally format the sources with `lucidc fmt`, and document the contract with `///`.

## From v0.11 to v0.12

Step 12a changes no form and no produced Clarity. Two changes can matter to a project:

| v0.11 | v0.12 | Section |
|---|---|---|
| A block comment ends at the first `*/`: in `/* see src/*.luc */`, the `/*` of `src/*.luc` is text | Block comments nest: that `/*` opens a comment, and the first comment is left unterminated, an error that names the inner `/*`. Close it, or write it differently (`src/ *.luc`) | [Comments](contracts.md#comments) |
| Errors written `path:line:col: message`, and without a position as the message alone | `path:line:col: error: message`, and `lucidc: error: message`; a script that reads the output of the compiler expects `error: ` after the position | [Error messages](project.md#error-messages) |

Step 12b gives a Lucid form to the last four primitives that needed a `clarity` block, and to `to-consensus-buff?`. The blocks of v0.11 still compile, with the same Clarity; the Lucid form gives the same Clarity, without writing the type twice nor translating the names of the source. Two new names are reserved, and two warnings added:

| v0.11 | v0.12 | Section |
|---|---|---|
| `clarity<uint?> { (get-stacks-block-info? time (var-get written-at)) }` | `block.info(written_at).time` | [Blocks read at a height](stdlib.md#blocks-read-at-a-height) |
| `clarity<Buff<32>?> { (get-tenure-info? vrf-seed h) }` | `block.tenure_info(h).vrf_seed`; every property: `time`, `vrf_seed`, `burnchain_header_hash`, `miner_address`, `miner_spend_winner`, `miner_spend_total`, `block_reward` | [Blocks read at a height](stdlib.md#blocks-read-at-a-height) |
| `clarity<Buff<32>?> { (get-burn-block-info? header-hash h) }`; `pox-addrs` with its 76-character type copied | `block.burn_info(h).header_hash`, `block.burn_info(h).pox_addrs`, `block.burn_info(h).pox_addrs.payout` | [Blocks read at a height](stdlib.md#blocks-read-at-a-height) |
| `clarity<Order?> { (from-consensus-buff? (tuple (user principal) (amount uint)) payload) }` | `from_consensus_buff<Order>(payload)`: the struct is not copied in Clarity | [Consensus encoding](stdlib.md#consensus-encoding) |
| ``clarity::`to-consensus-buff?`(x)``, a `Buff<N>?` whose `N` only Clarinet knew | `to_consensus_buff(x)`, with `N` computed by the type checker; the qualified form remains | [Consensus encoding](stdlib.md#consensus-encoding) |
| `get-block-info?` (Clarity 1 and 2; unavailable since Clarity 3) | `time`: `block.tenure_info(h).time`, the Bitcoin time that `get-block-info? time` read, or `block.info(h).time`, the time of the Stacks block; `id-header-hash`, `header-hash`: `block.info(h)`; `vrf-seed`, `burnchain-header-hash`, `miner-address`, `miner-spend-winner`, `miner-spend-total`, `block-reward`: `block.tenure_info(h)` | [Blocks read at a height](stdlib.md#blocks-read-at-a-height) |
| A declaration, a parameter or a binding named `from_consensus_buff` or `to_consensus_buff` | Refused: rename it (`` `to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the binding ``) | [Naming](naming.md) |
| — | Warnings `unreadable-height` (`block.info(block.height)`, always `none`) and `height-domain` (`block.tenure_height` given to `block.tenure_info`, which takes a Stacks height…) | [Warnings](warnings.md) |

Step 12c refuses before Clarinet what Clarinet refused, and changes the Clarity only of functions that the simnet could not deploy:

| v0.12 before 12c | v0.12 since 12c | Section |
|---|---|---|
| `m.set`, `m.insert`, `m.delete`, a mint, a burn, a transfer, a call of a function that writes (also given to `map`, `filter` or `fold`), a call through a trait or a constant, a public function of another contract, in a `readonly` function: refused by Clarinet (`expecting read-only statements, detected a writing operation`, at the start of the function) | Refused by the compiler, at each operation, with the chain of calls. Nothing that Clarinet accepted is refused. A call through a constant, `ORACLE.price(1)`, is written with the literal, `.oracle.price(1)`, to stay in a `readonly` function | [Read-only functions](types.md#read-only-functions) |
| A function whose terminal guards with statements (S1) nest its Clarity deeper than 41 lists: accepted by `clarinet check`, refused by the simnet (`Failed to deserialize vm.Value`) | Lowered flat, `(asserts! (not c) (begin A e))`, with the same behaviour: its Clarity changes, and it deploys in the simnet | [Depth](control-flow.md#depth-of-the-produced-clarity) |
| A function nested deeper than the simnet deploys, by the source itself | Warning `deep-nesting`: with `--deny-warnings` or `"deny_warnings": true`, the compilation now fails. Move part of the body into a private function, or write `@allow(deep-nesting)` before the function | [Warnings](warnings.md) |
| More than 132 nested lists: refused by Clarinet (`AST has too deep of an expression nesting`) | Refused by the compiler, at the position of the list too deep | [Depth](control-flow.md#depth-of-the-produced-clarity) |

Step 12d unifies imports, at the top of the file. It is a breaking change: each form of v0.11 below is refused, with a message that gives the new one at its position, and the repository (examples, corpus, tests) was migrated in the same step. The Clarity of a migrated program does not change: the six contracts of `examples/clarity/` and the eight compiled ports of the corpus are byte-identical.

| v0.11 | v0.12 since 12d | Section |
|---|---|---|
| `contract Market { use Sip010 from 'SP3FB….sip-010-trait-ft-standard::sip-010-trait; … }` | `import { sip-010-trait as Sip010 } from 'SP3FB….sip-010-trait-ft-standard;` before `contract`; the trait is written with its hyphens or in snake_case, `sip_010_trait`. `use-trait` is emitted when a type of the contract names `Sip010`: an alias that no type names, which v0.11 declared anyway, gives none, and the warning `unused-import` unless `implements` names it | [Traits](imports.md#traits) |
| `contract Coin { implements 'SP3FB….sip-010-trait-ft-standard::sip-010-trait; … }` | In the header: `contract Coin implements 'SP3FB….sip-010-trait-ft-standard::sip-010-trait {`, or `contract Coin implements Sip010 {` with the import above; several traits are separated by commas. `impl-trait` comes first in the Clarity, as when `implements` was the first declaration | [Traits](imports.md#traits) |
| `module Sale { struct Quote { … } }` | `struct Quote { … }` at the top level of the file: a file without `contract` is a module | [Modules](imports.md#modules) |
| `import type { Quote } from "./types/Sale.luc";` anywhere among the declarations | `import { Quote } from "./types/Sale.luc";` before `contract` (or before the structs of a file without `contract`) | [Imports](imports.md#imports) |
| A constant copied into each contract that needs it | `import { ERR_SALE } from "./types/Sale.luc";`: a constant whose value is fixed is shared like a struct; its integer literals carry their type (`err(401u)`, or an annotation) | [Modules](imports.md#modules) |
| `.clarity_coin.transfer(…)` at each call, or `const COIN = .clarity_coin;` | Optional: `import coin from .clarity_coin;` then `coin.transfer(…)`, with the same Clarity (the literal). The contract must be known, as for a call. A call to a read-only function through a constant, refused in a `readonly` function since 12c, is accepted through the import | [Calling another contract](imports.md#calling-another-contract) |
| `--dep coin=Coin.luc`, read as Clarity, with an empty interface | The Lucid contract is compiled with the input, under the local name `coin`, and the input is checked against its interface; a `.luc` in `dependencies` of the manifest is refused: it belongs to `contracts` | [Building a project](project.md#dependencies) |
| — | Warning `unused-import`: a name imported that the file never uses. `@allow(…)` can also be written before an import | [Warnings](warnings.md) |

Step 12e changes no form and no produced Clarity; it adds a declaration, a warning and the lints of Clarinet, which can stop a build under `--deny-warnings`:

| v0.12 before 12e | v0.12 since 12e | Section |
|---|---|---|
| A bound repeated at each use: `memo: Buff<34>?` in each function, map and trait | Optional: `type Memo = Buff<34>?;` once, in the contract or in a shared file, then `memo: Memo`; the Clarity is the same. `type` is a word of the language at the start of a declaration only | [Type aliases](types.md#type-aliases) |
| `coin.transfer(amount, sender, recipient)` or `coin.burn(amount, owner)` on a token of the contract, with `sender` a parameter of a public function that nothing compares with the caller: silent | Warning `unchecked-sender`. Check the sender first, `require(tx.sender == sender, ERR_NOT_OWNER);` (with `\|\| contract.caller == sender` for a contract that acts for its caller), or write `@allow(unchecked-sender)` before a transfer that another check authorises (an owner, an operator) | [Warnings](warnings.md) |
| The lints of Clarinet on the produced Clarity (an unused constant, a variable never written, a single-field tuple…): lost | Relayed as warnings `clarinet:<lint>`, at the Lucid declaration. Remove what is unused, or write `@allow(clarinet:unused_const)` before `contract` or a function, or `"allow": ["clarinet:unused_const"]` in `lucid.json`; `--deny-warnings` counts them. The `Clarinet.toml` that `lucidc build` writes holds the `[linter]` section | [Lints of Clarinet](warnings.md#lints-of-clarinet) |

At the closing, 0.12.0 refuses a struct that has the name of a trait imported under an alias, as 12e already refused a type alias: `Trait<Reader>` would name the trait and `x: Reader` the struct (`` `Reader` is already the name of the imported trait `Reader` (line 4), which `Trait<Reader>` names; rename the struct ``). Rename one of them, the struct or the alias of the import ([Traits](imports.md#traits)).

## From v0.10 to v0.11

The v0.10 spellings to change; the linked sections give the rules and the messages. The Clarity of a migrated program does not change, except the name of its ignored bindings (`_x` publishes `x_`).

| v0.10 spelling | v0.11 spelling | Section |
|---|---|---|
| Names in camelCase: `lastId`, `getNFTById`, `apeClub2`; `sip010Trait` to designate `sip-010-trait` | snake_case, with the same Clarity name: `last_id`, `get_nft_by_id`, `ape_club2`; `sip_010_trait`. A capital letter is refused with the exact spelling | [Names in snake_case](naming.md#names-in-snake_case) |
| Standard library in camelCase: `stx.balanceOf`, `block.burnHeight`, `o.isSome()`, `xs.asMaxLen(20)`, `xs.replaceAt(i, x)`, `allAssetsUnsafe`, `` clarity::`bit-and` `` | `stx.balance_of`, `block.burn_height`, `o.is_some()`, `xs.as_max_len(20)`, `xs.replace_at(i, x)`, `all_assets_unsafe`, `clarity::bit_and` | [Naming](naming.md) |
| A reference that does not keep the declared spelling (`TOTAL` or `Total` for `total`, `last_id` for `lastId`), accepted with the `inexact-reference` warning | The declared spelling: anything else is an error | [Names in snake_case](naming.md#names-in-snake_case) |
| `const maxSupply` | `const MAX_SUPPLY`, published as written | [Constants and type names](naming.md#constants-and-type-names) |
| `contract myToken`, `contract NFTMarket`, `use sip010 from …` | PascalCase, one capital per word for the `contract` label: `contract MyToken`, `contract NftMarket`, `use Sip010 from …` | [Constants and type names](naming.md#constants-and-type-names) |
| Published name declared between backticks: ``state `lastId`: uint``, ``nonfungible `Megapont-Ape-Club`: Token<uint>``, parameter `` `principal` `` | `@name("lastId") state last_id: uint`, `@name("Megapont-Ape-Club") nonfungible megapont_ape_club: Token<uint>`, `@name("principal") loan_principal`; references use the Lucid name | [`@name("…")`: publishing another name](naming.md#name-publishing-another-name) |
| Backticks around a name that has a Lucid spelling (`` `last-id` ``), `.bnsV2` for `.BNS-V2` | `last_id`, `.BNS-V2`; backticks only designate a name that has no Lucid spelling (`` `getRawValue` ``) | [Names of other contracts](naming.md#names-of-other-contracts) |
| Ignored binding `_x`, published `x`; `_memo` on a `public` or `readonly` parameter | Published `x_`; on a published parameter, refused: write `memo` | [The `_` prefix](naming.md#the-_-prefix-a-binding-ignored-on-purpose) |
| `fungible gold: Token = 1_000_000;` | `fungible gold: Token(max_supply: 1_000_000);`; the old spelling is refused, the cap not being an initial supply | [Tokens](storage.md#tokens) |
| `m.set(k, v);`, `x = x + e;`, `clarity::merge(p, { f: x })` | Optional: `m[k] = v;`, `x += e;`, `{ ...p, f: x }`, with the same Clarity | [Storage](storage.md) |
| `m.insert(k, v);` whose result is ignored | Warning `unchecked-insert`: `m[k] = v;`, `require(m.insert(k, v), ERR);` or `let _ = m.insert(k, v);`, depending on the intent | [Insert and delete](storage.md#insert-and-delete) |
| Assignment in a `readonly` function, refused by Clarinet | Refused by the compiler, on the statement | [Read-only functions](types.md#read-only-functions) |
| Control flow | Nothing to change: each new form (guard in any block, `if let … else`, statement `match`) was refused; a few messages change | [Control flow](control-flow.md) |
| `xs.fold(f, …)` with a function `f(acc, x)` written for a `reduce`, whose reverse order also type-checks | Warning `fold-order`: declare `f(x, acc)`, the element first | [Lists, `fold`](lists.md#fold) |
| `@allow(inexact-reference)` | Remove it: the warning no longer exists | [Warnings](warnings.md) |
| An `@allow(name)` that silences nothing | Reported by `unused-allow`: remove it. `@allow` can also be written before a statement | [Warnings](warnings.md) |
| `"denyWarnings": true` in `lucid.json` | `"deny_warnings": true`; the old key is refused (`` <path>/lucid.json:LINE:COLUMN: error: `denyWarnings` is written `deny_warnings` since 0.11 ``) | [Building a project](project.md) |
| — | Field `"allow": ["name", …]` of `lucid.json`: an `@allow(name)` before each `contract` of the project | [Warnings](warnings.md) |

v0.11 has ten warnings (eight in v0.10; fifteen in v0.12, see [Warnings](warnings.md)): `inexact-reference` became an error; `unchecked-insert`, `fold-order` and `unused-allow` were added; `non-camel-case`, introduced in step 11a to report snake_case while Lucid was written in camelCase, was removed in step 11d along with the tolerance it reported. Its name is refused with the reason, in `@allow(…)` as in `"allow"`: a project written during steps 11a to 11c moves to snake_case by the same conversion (see [Naming](#naming) below).

### Naming

v0.11 is a breaking change: the old spellings are refused, with a message that gives the new one. The produced Clarity does not change, except the name of ignored bindings (`_x` publishes `x_` instead of `x`). Names move from the camelCase of v0.10 to snake_case (11d): each compound name changes its spelling, not its published name. Rules and messages: [Naming](naming.md).

| v0.10 spelling | v0.11 spelling |
|---|---|
| `lastId`, `getBalance`, `tokenId` (camelCase) | `last_id`, `get_balance`, `token_id`: the same Clarity name |
| `getNFTById`, `getURI` | `get_nft_by_id`, `get_uri` |
| `sip010Trait` for `sip-010-trait`, `apeClub2` | `sip_010_trait`, `ape_club2` (or `ape_club_2` for `ape-club-2`) |
| `last_id` for a variable `lastId`, `TOTAL` for `total` | The declared spelling: `last_id`, `total` |
| `` `last-id` `` for `lastId` | `last_id` |
| ``state `lastId`: uint`` (ABI in camelCase) | `@name("lastId") state last_id: uint` |
| ``nonfungible `Megapont-Ape-Club`: Token<uint>`` then `` `Megapont-Ape-Club`.ownerOf(id) `` | `@name("Megapont-Ape-Club") nonfungible megapont_ape_club: Token<uint>` then `megapont_ape_club.owner_of(id)` |
| Parameter `` `principal` `` | `@name("principal") loan_principal` |
| `const maxSupply` | `const MAX_SUPPLY` |
| `stx.balanceOf`, `block.burnHeight`, `chain.isMainnet`, `coin.ownerOf`, `coin.totalSupply()` | `stx.balance_of`, `block.burn_height`, `chain.is_mainnet`, `coin.owner_of`, `coin.total_supply()` |
| `o.isSome()`, `r.isOk()`, `xs.indexOf(x)`, `xs.elementAt(i)`, `xs.replaceAt(i, x)`, `xs.asMaxLen(20)` | `o.is_some()`, `r.is_ok()`, `xs.index_of(x)`, `xs.element_at(i)`, `xs.replace_at(i, x)`, `xs.as_max_len(20)` |
| `allAssetsUnsafe` | `all_assets_unsafe` |
| `` clarity::`bit-and` ``, `` clarity::`stx-get-balance` `` | `clarity::bit_and`, `clarity::stx_get_balance` |
| `.bnsV2` | `.BNS-V2` |
| Actual method `getRawValue` called as `getRawValue` | `` `getRawValue` `` |
| `_memo` on a `public` or `readonly` parameter | `memo` |
| `use sip010 from …` | `use Sip010 from …` |
| `contract myToken`, `contract NFTMarket` | `contract MyToken`, `contract NftMarket` (PascalCase, one capital per word) |
| `@allow(inexact-reference)` | Remove it: the warning no longer exists |

Storage (11b) and control flow (11c) have their own tables: `Token = 1_000_000` becomes `Token(max_supply: 1_000_000)`, for example.

**From steps 11a to 11c.** Sources written in the meantime, in strict camelCase, move to snake_case by the same conversion: each camelCase name `lastId` becomes `last_id`, `sip_010Trait` becomes `sip_010_trait`, `getX_coordinate` becomes `get_x_coordinate`, the standard library included. The `non-camel-case` warning no longer exists: `@allow(non-camel-case)` and `"allow": ["non-camel-case"]` are refused like an unknown name, with the reason: `` unknown warning `non-camel-case` in `allow` (removed in 0.11: names are written in snake_case) ``. The produced Clarity does not change: the repository (examples, corpus, tests) was migrated this way, with byte-identical Clarity.

#### `@abi(kebab)` is obsolete

The v0.4 directive limited the conversion to exported functions. It is still accepted before `contract` and no longer has any effect. **Migrating from v0.7**: remove the directive and the backticks that became useless. Private functions, parameters, variables, maps, tokens, fields and bindings change their Clarity name (`lastId` published `lastId`, `last_id` publishes `last-id`). To keep a name already published, use `@name("lastId")` (since v0.11). A binding can no longer bear the name of a declaration of the contract.

### Storage

The breaking change comes down to one spelling: the supply cap of a token. The other forms are added next to the old ones, and both the examples and the corpus have migrated, with the same Clarity. Rules: [Storage](storage.md), and [SPEC.md, section 3](../SPEC.md#3-core-grammar).

| v0.10 spelling | v0.11 spelling |
|---|---|
| `fungible gold: Token = 1_000_000;` | `fungible gold: Token(max_supply: 1_000_000);` (the old one is refused) |
| `m.set(k, v);` whose result is not read | `m[k] = v;` (`.set` is still accepted) |
| `x = x + e;` | `x += e;` (the old one remains valid) |
| `clarity::merge(p, { f: x })` | `{ ...p, f: x }` |
| `m.insert(k, v);` | Depending on the intent, `m[k] = v;`, `require(m.insert(k, v), ERR);` or `let _ = m.insert(k, v);` (otherwise warning `unchecked-insert`) |
| An assignment in a `readonly` function, refused by Clarinet | Refused by the compiler, on the statement |

### Control flow

For control flow, everything is additive: a v0.10 spelling, its names moved to snake_case (see [Naming](naming.md)), stays valid and keeps its Clarity. These forms, refused until then, are accepted (rules: [Control flow](control-flow.md)). The v0.10 compiler wrote its messages in French; they are quoted here in translation.

| Refused in v0.10 | Accepted in v0.11 |
|---|---|
| `return` in the block of an `if let` or of a statement `if` ("return forbidden in the statement block of if let", "return leaves the function…") | A guard in any statement block: `asserts!` in place |
| `if let … { } else { }` ("identifier expected") | `else`, `else if`, `else if let` |
| `if let ok(v) = r`, `if let err(e) = r` ("`some` expected") | Accepted |
| `let y = if let some(v) = o { v } else { 0 };` ("if let is only accepted as a statement") | Accepted |
| `some(m) => require(…)` in a `match` ("identifier expected") | A single statement in a branch |
| `if c { return 1; } else if d { return 2; }` without a final `else` | Successive guards |
| `if c { s = 1; } else { return ok(1); }` ("inconsistent if branches") | A statement one of whose branches returns |
| A guard in the body of `as contract` | Accepted |
| A function body ended by a `match` whose branches all return | Accepted |

Messages that change: "return leaves the function: it is only accepted at the end of the function…" becomes `return ends a block whose value is read (here: …)`, "statement after return" becomes `` unreachable statement: return ends the block, expected `}` ``, "inconsistent if branches" becomes `inconsistent branches: …`, and the refusal of `return` in the body of `as contract` now applies only to its end and cites the guard. Dedicated messages replace "identifier expected": `let { a, b } = t` (`` destructuring `let { … } = …` is not available yet: bind each field, `let a = t.a; let b = t.b;` ``), `let mut`, `let v = return n;` (`` return is written at the start of a statement, `return e;`, and leaves the function… ``), `return;`, an `else` separated from its `if` by `;`, a misplaced `@allow` or `@name` (`@name` before a statement, `@allow` followed by no statement).

## From v0.7 to v0.8: Clarity 7 only

Since v0.8, Lucid generates only Clarity 7, at epoch 4.1; the Clarity 6 target (epoch 4.0) of earlier editions is removed. To migrate from an edition that accepted both targets:

- Remove `--epoch 4.0` from commands and scripts. The `--epoch` option remains, for the next version of Clarity, with `4.1` as the only accepted value. `--epoch 4.0` is refused:

  ```text
  epoch 4.0 (Clarity 6) is retired: since v0.8, Lucid generates only Clarity 7 (epoch 4.1); remove `--epoch 4.0` or the `epoch` field of the manifest, or give 4.1
  ```

- In `lucid.json`, remove `"epoch": "4.0"` or write `"4.1"`. The field remains optional; `"4.0"` is refused with the same message.
- A `build/4.0/` folder produced by an earlier edition is no longer updated; it can be deleted. The active output is in `build/4.1/`.
- The produced Clarity does not change: the six contracts of `examples/clarity/` are those the 4.1 target already produced, and the suites that compared both targets got the same text there.

A dependency deployed in an earlier version of Clarity keeps it: see [Building a project](project.md) for the `.json` file next to its `.clar`.

`require(c, e)` returns `e` as it is, where v0.7 wrapped a code in `err`: give it the error value, `err(…)` or an error constant.
