# Lucid documentation

[Getting started](getting-started.md) installs the compiler and builds a first contract; [A tour of Lucid](tour.md) shows the whole language on one page. The guides start from what you know. The language pages teach Lucid topic by topic, in reading order, with the Clarity each form produces. The compiler pages cover its tasks, and the reference is for looking things up. The [specification](../SPEC.md) states the grammar and the translation rules in one place.

## Start

| Page | Content |
|---|---|
| [Getting started](getting-started.md) | Install `lucidc`, start a project with `lucidc new`, build it, read its Clarity, check it; editors and the playground |
| [A tour of Lucid](tour.md) | Each part of the language in a few lines: a contract, errors, maps, types, `if` and `match`, lists, tokens, asset outflows, calls and traits, doc comments, warnings |
| [Selling an NFT for Clarity Coin](../examples/SALE.md) | The marketplace example: listing, buying, rollback, error codes |

## Guides

| Page | Content |
|---|---|
| [Coming from Solidity](guide-solidity.md) | What carries over, and what differs on Stacks: calls back into a contract, loops, post-conditions, `contract.caller` and `tx.sender`, maps, responses, integers, principals |
| [Coming from Clarity](guide-clarity.md) | The Lucid of each Clarity form, and how to bring an existing project over |
| [Testing a project](guide-testing.md) | Vitest and the Clarinet SDK on the build of `lucidc build`: the setup, a first test, the names and values of Lucid in a test, other senders, blocks, events, balances, a project with dependencies |
| [Auditing the Clarity](guide-audit.md) | Where the Clarity is, how to read it against its source, what to check before deploying, how to compare two builds, and a project with the contract deployed |
| [How Lucid is verified](verification.md) | What each check establishes and what was measured: the concordance oracle, mutations, the corpus, the cost of the Clarity Coin transfer, each suite, the documentation, the coverage matrix |

## The language

| Page | Content |
|---|---|
| [Contracts](contracts.md) | The `contract` block and its declarations, public, read-only and private functions, recursion, comments, trailing commas |
| [Values and types](types.md) | The types and their Clarity, integer literals, optionals and responses, `match`, type aliases, what the type checker checks, read-only functions |
| [Storage](storage.md) | `state`, maps and tokens: assignment, compound assignments, `insert` and `delete`, the tuple spread, supply caps, the operations of a token |
| [Reporting errors](errors.md) | Error constants and `require`, `?? return`, `?`, a default with `??`, forcing with `!`, and what an exit undoes |
| [Control flow](control-flow.md) | `if`, guards, statements in branches, `if let`, where `return` can end a block, guards in `as contract`, the depth of the produced Clarity |
| [Lists](lists.md) | `map`, `filter` and `fold` with a named function, a list of responses, `as_max_len`, reading an element |
| [Asset outflows](assets.md) | `as contract` and `restrict assets`: the allowances, `all_assets_unsafe`, the value of the block, the end of its body |
| [Imports and traits](imports.md) | Imports, calling another contract, the contracts that Clarinet provides, traits, a trait as a parameter, sharing structs and constants between files |
| [Naming](naming.md) | Names in snake_case published in kebab-case, constants and type names, `@name("…")`, ignored bindings, the names of other contracts, collisions, deployment names |
| [Documenting a contract](documentation.md) | `///` doc comments, the tags `@param` and `@error`, links, the errors a function returns, doc comments in the published Clarity, the reference that `lucidc doc` writes and its error catalogue |
| [Properties and invariants](properties.md) | Test files, `property`, `assume` and `assert`, `?` in a property, `invariant` and `called`, `lucidc test` with Rendezvous, a project with dependencies, the names that Rendezvous reads |

## Using the compiler

| Page | Content |
|---|---|
| [Building a project](project.md) | `lucidc new`, `lucidc build`, the `lucid.json` manifest, build outputs, `--check` and the pin of the compiler, `lucidc check`, the reference of a project with `lucidc doc`, the documentation searched with `lucidc docs`, a single contract, dependencies and `lucidc deps`, a deployed contract verified with `lucidc verify`, two interfaces compared with `lucidc abi diff`, error messages and their JSON |
| [Importing a Clarity contract](import.md) | `lucidc import`: a Lucid project from a deployed contract or a file, what it keeps in Clarity, migrates or refuses, said in the Lucid at its line, and how to check the import, then with `lucidc verify` |
| [The mainnet, imported](mainnet.md) | What `lucidc import` gives on a sample of 2,000 families of mainnet contracts: how many import with no `clarity` block, what stays in blocks and why, what is refused, the behaviour against the originals, `lucidc build` offline, the time of an import |
| [Formatting](formatting.md) | `lucidc fmt`: the one layout of Lucid, `--check` for continuous integration, and the rules: blank lines, blocks, lists, operators, parentheses, comments |
| [Editors](editors.md) | The VS Code extension, the language server `lucidc lsp`, Neovim and Helix, `lucidc check` and `lucidc fmt -` in any other editor, the tree-sitter grammar |
| [Agents](agents.md) | `lucidc mcp`, the server of the Model Context Protocol: its tools, the loop of an agent writing Lucid, the `AGENTS.md` of a project, and its configuration in a client, with add-mcp, the plugin for Claude Code or the bundle for Claude Desktop; the tools that the site's pages give an agent in a browser |
| [Deploying on testnet](testnet.md) | The mainnet ids in the sources, what Clarinet replaces on testnet by itself, `[remaps]` for the other contracts, the copies of the SIP traits, the addresses on both networks |

## Reference

| Page | Content |
|---|---|
| [Standard library](stdlib.md) | STX and the context of a call, blocks read at a height, consensus encoding, methods of values, hashes and conversions, `r.ok()` and `r.err()`, bitwise operators and powers, signatures, Bitcoin and principals, `clarity::` |
| [Warnings](warnings.md) | Each of the twenty warnings with its example, the lints of Clarinet that Lucid relays, `--deny-warnings`, `@allow(…)` and the `allow` field of the manifest |

The site adds pages generated from the compiler: the Clarity primitives, where a Clarity name is looked up for its Lucid form, the command line and the contracts that the compiler knows. Its Warnings page opens with the table of the warnings, from the compiler too.

## The project

[Specification](../SPEC.md) · [Changelog](../CHANGELOG.md) · [Roadmap](../PLAN.md) · [Contributing](../CONTRIBUTING.md) · [Running the tests](testing.md) · [Coverage matrix](coverage-matrix.html) (open the file locally) · [Corpus provenance](../corpus/SOURCES.md) · [Friction log](../corpus/BACKLOG.md)
