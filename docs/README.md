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
| [Auditing the Clarity](guide-audit.md) | Where the Clarity is, how to read it against its source, what to check before deploying, how to compare two builds |
| [How Lucid is verified](verification.md) | What each suite checks and what was measured: the Rust tests, the suites, the documentation, the coverage matrix, the concordance oracle, mutations, the corpus, the cost of the Clarity Coin transfer |

## The language

| Page | Content |
|---|---|
| [Values and types](types.md) | The types and their Clarity, integer literals, optionals and responses, `match`, type aliases, what the type checker checks, read-only functions |
| [Storage](storage.md) | `state`, maps and tokens: assignment, compound assignments, `insert` and `delete`, the tuple spread, supply caps, the operations of a token |
| [Reporting errors](errors.md) | Error constants and `require`, `?? return`, `?`, a default with `??`, forcing with `!`, and what an exit undoes |
| [Control flow](control-flow.md) | `if`, guards, statements in branches, `if let`, where `return` can end a block, guards in `as contract`, the depth of the produced Clarity |
| [Lists](lists.md) | `map`, `filter` and `fold` with a named function, a list of responses, `as_max_len`, reading an element |
| [Asset outflows](assets.md) | `as contract` and `restrict assets`: the allowances, `all_assets_unsafe`, the value of the block, the end of its body |
| [Contracts](contracts.md) | The `contract` block and its declarations, public, read-only and private functions, comments, trailing commas |
| [Imports and traits](imports.md) | Imports, calling another contract, the contracts that Clarinet provides, traits, a trait as a parameter, sharing structs and constants between files |
| [Naming](naming.md) | Names in snake_case published in kebab-case, constants and type names, `@name("…")`, ignored bindings, the names of other contracts, collisions, deployment names |
| [Documenting a contract](documentation.md) | `///` doc comments, the tags `@param` and `@error`, links, the errors a function returns, doc comments in the published Clarity |

## Using the compiler

| Page | Content |
|---|---|
| [Building a project](project.md) | `lucidc new`, `lucidc build`, the `lucid.json` manifest, build outputs, compiling a single contract, dependencies, validation by Clarinet, error messages |
| [Formatting](formatting.md) | `lucidc fmt`: the one layout of Lucid, its rules, `--check` for continuous integration, standard input for an editor |
| [Editors](editors.md) | The language server `lucidc lsp`, the VS Code extension, its client, the configuration of Neovim and Helix, the tree-sitter grammar and how an editor uses it, the diagnostics of `lucidc check` and `lucidc fmt -` in any editor |
| [Deploying on testnet](testnet.md) | The mainnet ids in the sources, what Clarinet replaces on testnet by itself, `[remaps]` for the other contracts, the copies of the SIP traits, the addresses on both networks |

## Reference

| Page | Content |
|---|---|
| [Standard library](stdlib.md) | STX, context roots (`stx`, `contract`, `block`, `chain`, `tx`), signatures, Bitcoin and principals (`secp256k1`, `secp256r1`, `ed25519`, `bitcoin`, `principal`), blocks read at a height, consensus encoding, value methods, hashes, conversions, integers and principals, `r.ok()` and `r.err()`, list literals, `clarity::` |
| [Warnings](warnings.md) | The twenty warnings, the lints of Clarinet that Lucid relays, `--deny-warnings`, `@allow(…)` and the `allow` field of the manifest |

The site adds pages generated from the compiler: the Clarity primitives, where a Clarity name is looked up for its Lucid form, the command line and the contracts that the compiler knows. Its Warnings page opens with the table of the warnings, from the compiler too.

## The project

[Specification](../SPEC.md) · [Changelog](../CHANGELOG.md) · [Roadmap](../PLAN.md) · [Contributing](../CONTRIBUTING.md) · [Running the tests](testing.md) · [Coverage matrix](coverage-matrix.html) (open the file locally) · [Corpus provenance](../corpus/SOURCES.md) · [Friction log](../corpus/BACKLOG.md)
