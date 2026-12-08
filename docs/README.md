# Lucid documentation

The guides start from what you know; the language guide describes Lucid topic by topic, with the Clarity each form produces and the messages the compiler gives; the pages on the compiler cover projects, deployment, formatting and editors. The [specification](../SPEC.md) states the grammar and the translation rules in one place.

## Guides

| Page | Content |
|---|---|
| [Lucid for Solidity and TypeScript developers](guide-solidity.md) | What carries over, and what differs on Stacks: calls back into a contract, loops, post-conditions, `contract.caller` and `tx.sender`, maps, responses, integers, principals |
| [From Clarity to Lucid](guide-clarity.md) | The Lucid of each Clarity form, and how to bring an existing project over |
| [Auditing the produced Clarity](guide-audit.md) | Where the Clarity is, how to read it against its source, what to check before deploying, how to compare two builds |

## Language guide

| Page | Content |
|---|---|
| [Naming](naming.md) | Lucid names and Clarity names: the three classes of names, the conversion rule, `@name("…")`, external names, collisions, deployment names |
| [Values and types](types.md) | `match`, `?` propagation and token operations; type aliases; the type checker, integer literals, read-only functions, what is left to Clarinet |
| [Storage](storage.md) | `state`, maps and tokens: `m[k] = v`, compound assignments, the tuple spread, `insert`, supply caps |
| [Control flow](control-flow.md) | The three block positions, guards, `if let`, `match` as a statement, what the compiler produces, the depth of the produced Clarity |
| [Reporting errors](errors.md) | Error constants, `require`, `?? return` and when its exit value is evaluated |
| [Lists](lists.md) | `map`, `filter`, `fold`, `as_max_len`, indexing with brackets, typing rules and pitfalls |
| [Asset outflows](assets.md) | `as contract`, `restrict assets`, allowances and `burn` |
| [Contracts, imports and traits](contracts.md) | The `contract` block, comments, commas, imports (the structs, type aliases and constants of a file, a contract and its traits by name), calling other contracts, traits |
| [Documenting a contract](documentation.md) | Doc comments: `///` before a declaration, Markdown, the summary, `[name]` links, the tags `@param` and `@error`, the errors that each function returns, the warnings `unused-doc`, `doc-tag`, `doc-reference` and `doc-errors` |
| [Standard library](stdlib.md) | Reference: STX, context roots (`stx`, `contract`, `block`, `chain`, `tx`), signatures, Bitcoin and principals (`secp256k1`, `secp256r1`, `ed25519`, `bitcoin`, `principal`), blocks read at a height, consensus encoding, value methods, hashes, conversions, integers and principals, `r.ok()` and `r.err()`, list literals, `clarity::` |
| [Warnings](warnings.md) | The twenty warnings, the lints of Clarinet that Lucid relays, `--deny-warnings`, `@allow(…)` and the `allow` field of the manifest |

## Using the compiler

| Page | Content |
|---|---|
| [Building a project](project.md) | `lucidc new`, `lucidc build`, the `lucid.json` manifest, build outputs, compiling a single contract, dependencies, validation by Clarinet, error messages |
| [Deploying on testnet](testnet.md) | The mainnet ids in the sources, what Clarinet replaces on testnet by itself, `[remaps]` for the other contracts, the copies of the SIP traits, the addresses on both networks |
| [Formatting](formatting.md) | `lucidc fmt`: the one layout of Lucid, its rules, `--check` for continuous integration, standard input for an editor |
| [Editors](editors.md) | The language server `lucidc lsp`, the VS Code extension, its client, the configuration of Neovim and Helix, the tree-sitter grammar and how an editor uses it, the diagnostics of `lucidc check` and `lucidc fmt -` in any editor |
| [The examples](examples.md) | The nine example contracts, and the cost of the Clarity Coin transfer compared with the Stacks Cookbook |
| [Selling an NFT for Clarity Coin](../examples/SALE.md) | The marketplace example: listing, buying, rollback, error codes |

## Verification

| Page | Content |
|---|---|
| [How Lucid is verified](verification.md) | What each suite checks and what was measured: the Rust tests, the suites, the documentation, the coverage matrix, the concordance oracle, mutations, the corpus |
| [Running the tests](testing.md) | The commands, for a contributor, and how to write a snippet that the suite checks |
| [Coverage matrix](coverage-matrix.html) | For each Clarity primitive, its Lucid form and the examples that run it (open the file locally) |
| [Corpus provenance](../corpus/SOURCES.md) | The fourteen real contracts ported to Lucid (eight, then the six of the Esbee DAO system), their sources and licences |
| [Friction log](../corpus/BACKLOG.md) | What porting the corpus revealed, measured version after version |

## Project

[Specification](../SPEC.md) · [Changelog](../CHANGELOG.md) · [Roadmap](../PLAN.md) · [Contributing](../CONTRIBUTING.md)
