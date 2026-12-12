---
name: lucid
description: "Write Lucid, the language for Stacks smart contracts that compiles to Clarity (.luc files, projects of a lucid.json), with lucidc: look up its documentation, check each edit, read the section of a diagnostic. Use it to write, fix, review or test Lucid, or to bring a Clarity or Solidity contract to Lucid."
---

# Lucid

Lucid is a language for Stacks smart contracts that compiles to Clarity: `.luc` files, and projects described by a `lucid.json`. Its syntax and its rules are its own; write it from its documentation, not from Clarity, Solidity or Rust.

- Search the documentation with lucid_docs_search whenever the construct, type, function or diagnostic you need is not documented in front of you; read a page or a section with lucid_docs_read.
- After each edit of a Lucid file, check it with lucid_check, and fix its errors before going on. A compile error is a normal result, `ok: false` with diagnostics.
- A diagnostic's `url` is its section of the documentation: give it to lucid_docs_read when the message alone does not say what to write. A diagnostic's `suggestions` give the replacement text at a range.

lucid_new gives the files of a project to start from; lucid_format gives the one layout of Lucid; lucid_from_clarity turns a Clarity contract into a Lucid project; lucid_test runs a project's properties and invariants. The tools write no source file: write what they return yourself.

## The commands

`lucidc mcp` gives these tools to the client of an agent (https://bertho-zero.github.io/lucid/docs/agents/). Each is a command of `lucidc` too, run in the folder of `lucid.json`:

| Tool | Command |
|---|---|
| `lucid_docs_search` | `lucidc docs search QUERY` |
| `lucid_docs_read` | `lucidc docs read [ID]` |
| `lucid_check` | `lucidc check [FILE.luc] --message-format json` |
| `lucid_format` | `lucidc fmt FILE.luc` |
| `lucid_from_clarity` | `lucidc import ADDRESS.name \| FILE.clar` |
| `lucid_new` | `lucidc new NAME --template TEMPLATE` |
| `lucid_test` | `lucidc test` |

`lucidc build` compiles the project as `lucidc check` does, and writes its Clarity. `--message-format json` gives each diagnostic with its `url`, which `lucidc docs read` takes.

## The documentation

The pages of the documentation of this compiler, by id, each with the anchors of its sections: `lucidc docs read storage` reads a page, `lucidc docs read storage#maps` a section, and `lucidc docs read` alone the table of contents, with what each page holds.

### Start

- `getting-started` Getting started: #install #clarinet #start-a-project #build #read-the-clarity #check #editors #the-playground #where-to-go-next
- `tour` A tour of Lucid: #a-contract #maps #types #errors #if-and-match #lists #tokens #asset-outflows #calling-contracts-and-traits #doc-comments #warnings #what-the-tour-leaves-out

### Guides

- `guide-solidity` Lucid for Solidity and TypeScript developers: #what-carries-over #the-constructor-is-init #calling-back-no-function-runs-twice-at-once #no-unbounded-loops #post-conditions #contractcaller-is-msgsender-txsender-is-txorigin #maps-and-variables-not-storage-slots #responses-not-revert #integers-uint-and-int-no-decimals #principals
- `guide-clarity` From Clarity to Lucid: #definitions-storage-and-control #calls-assets-and-lists #names-and-clarity-written-as-is #bringing-a-project-over
- `guide-testing` Testing a project: #setting-up #running-the-tests #a-first-test #names #checking-an-error #values #calling-as-another-account #reading-maps-and-state #advancing-blocks #reading-events #reading-balances #a-project-with-dependencies #coverage-and-costs
- `guide-audit` Auditing the produced Clarity: #where-it-is #reading-it #the-diagnostics-and-their-origin #before-deploying #comparing-two-builds #comparing-with-the-deployed-contract

### The language

- `contracts` Contracts: #a-contract #public-read-only-and-private-functions #code-run-at-deployment #recursion #comments #trailing-commas
- `types` Values and types: #types #integer-literals #optionals-and-responses #match #type-aliases #what-the-type-checker-checks #read-only-functions
- `storage` Storage: #state-variables #compound-assignments #maps #insert-and-delete #completing-a-tuple-the-spread #tokens
- `errors` Reporting errors: #error-constants #leaving-when-a-value-is-absent #passing-an-error-on #a-default-value #forcing-a-value #what-an-exit-undoes
- `control-flow` Control flow: #if-and-else #guards #statements-in-branches #if-let #where-return-can-end-a-block #guards-in-as-contract #exits-in-init #depth-of-the-produced-clarity
- `lists` Lists: #map #filter #fold #the-function-is-a-name #a-list-of-responses #bounding-a-list-as_max_len #reading-an-element
- `assets` Asset outflows: #paying-from-the-contract-as-contract #allowances #allowing-everything-all_assets_unsafe #limiting-what-a-call-takes-restrict-assets #the-value-of-the-block #the-end-of-the-body
- `imports` Imports and traits: #imports #calling-another-contract #the-contracts-that-clarinet-provides #traits #a-trait-as-a-parameter #modules-sharing-structs-and-constants
- `naming` Naming: #names-in-snake_case #constants-and-type-names #name-publishing-another-name #the-_-prefix-a-binding-ignored-on-purpose #names-of-other-contracts #collisions #deployment-name
- `documentation` Documenting a contract: #doc-comments #tags-param-and-error #links #the-errors-a-function-returns #doc-comments-in-the-published-clarity #the-reference-of-a-contract
- `properties` Properties and invariants: #a-test-file #properties #invariants #running-them #a-project-with-dependencies #names-that-rendezvous-reads

### Using the compiler

- `project` Building a project: #starting-a-project #building #the-manifest #build-outputs #checking-the-published-clarity #pinning-the-compiler #checking-without-writing #the-reference-of-a-project #searching-the-documentation #compiling-a-single-contract #dependencies #fetching-a-deployed-contract #verifying-a-deployed-contract #comparing-two-interfaces #error-messages #diagnostics-as-json #annotations-in-github-actions
- `import` Importing a Clarity contract: #importing-a-file #importing-a-deployed-contract #what-the-lucid-keeps #code-run-at-deployment #clarity-blocks #migrations #refusals #checking-the-import #converting-into-a-project #making-a-contract-yours #in-the-playground #the-report-as-json
- `formatting` Formatting: #formatting-files #the-layout #checking-the-layout #blank-lines #blocks #match #lists #operators #parentheses #types #comments #clarity-blocks
- `editors` Editors: #vs-code #the-language-server #neovim-and-helix #any-other-editor #the-tree-sitter-grammar #github
- `agents` Agents: #the-tools #the-loop #in-a-project #adding-it-to-a-client #on-the-site #without-a-server
- `testnet` Deploying on testnet: #write-the-mainnet-ids #publishing #the-other-contracts #the-sip-traits #addresses

### Reference

- `stdlib` Standard library: #stx-and-the-context-of-a-call #blocks-read-at-a-height #consensus-encoding #methods-of-values #hashes-conversions-integers-and-principals #the-value-or-the-error-of-a-result #bitwise-operators-and-powers #signatures-bitcoin-and-principals #clarity
- `primitives` Clarity primitives: #values-and-operators #storage #assets #context-and-chain #control-flow-and-errors #lists-and-callbacks #calls-and-events #declarations
- `warnings` Warnings: #the-warnings #lints-of-clarinet #making-warnings-blocking #silencing-a-warning
