# Lucid

[![CI](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml/badge.svg)](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml)

Lucid is a language for Stacks smart contracts that compiles to Clarity 7. It gives Clarity a syntax with blocks, infix operators, explicit types and early exits, and nothing else: every Lucid operation maps to a read, a write or an exit that you can find in the produced Clarity file, and that file is the contract you publish.

The compiler, `lucidc`, is written in Rust. It checks names and types itself, gives its diagnostics in Lucid terms on the faulty expression, then has Clarinet validate the contract it produces.

## Why Lucid

- **The published contract stays readable.** Lucid adds no runtime and no function you did not write: `require(c, ERR)` is `(asserts! c ERR)`, `m[k] = v;` is `(map-set m k v)`, `x?` is `(try! x)`. A name has one spelling in each language, `last_id` ↔ `last-id`, in both directions.
- **Errors before deployment, in Lucid terms.** The type checker answers before Clarinet, in one or two milliseconds, at the position of the faulty expression, and never refuses a program that Clarinet accepts. Twenty warnings flag constructs that compile but often hide a defect (`x!` that aborts without an error code, `tx.sender` inside `as contract`, an ignored `insert`, the time of the current block, always `none`, a token transfer from a sender that nothing checks, `10 ^ 6` written for a power…), and the lints that Clarinet finds in the produced Clarity are relayed.
- **Measured, not claimed.** Of the 148 entries active in Clarity 7, 146 have a dedicated Lucid form and the 2 others are aliases of one (`element-at`, `index-of`): none needs the qualified form `clarity::name(…)` any more (42 in 0.13.0), nor an embedded `clarity` block (4 in 0.11.0). The qualified form stays accepted, and names a native function for `map`, `filter` and `fold`. Every form is compiled and executed in simnet; the [coverage matrix](docs/coverage-matrix.html) shows the examples. Fourteen real contracts (DeFi lending, NFT collection, DAO, multisig, treasury, BNS resolver, and the six contracts of the Esbee DAO system, a pooled pox-5 staker with its receipts, treasury, sBTC bridge and DAO) were ported and are compared in simnet with their originals: results, events, balances and ABI, over 1,368 steps.

## Example

[examples/Token.luc](examples/Token.luc): the deployer can mint a capped fungible token, and the contract counts the mints of each recipient. Its `///` comments document it: the compiler checks the names they give and the errors that each function returns, and can copy them into the Clarity ([Documenting a contract](docs/documentation.md)).

```lucid
/// A token with a capped supply, which only its deployer can mint, and which counts the mints of
/// each recipient.
contract Token {
    /// The deployer, the only principal allowed to call [mint].
    const OWNER = tx.sender;
    /// The caller is not [OWNER].
    const OWNER_ONLY = err(100);
    /// The amount to mint is zero.
    const ZERO_AMOUNT = err(101);

    /// The token, its supply capped at 1,000,000 units.
    fungible token: Token(max_supply: 1_000_000);
    /// The number of mints that each recipient received.
    map mints: Map<principal, uint>;

    /// Mints `amount` units for `to`, and counts the mint in [mints].
    ///
    /// @param to Receiver of the units.
    /// @param amount Units to mint; more than zero.
    /// @error OWNER_ONLY
    /// @error ZERO_AMOUNT
    public fn mint(to: principal, amount: uint): Result<bool, uint> {
        require(contract.caller == OWNER, OWNER_ONLY);
        require(amount > 0, ZERO_AMOUNT);
        token.mint(amount, to)?;
        let previous = mints[to] ?? 0;
        mints[to] = previous + 1;
        return ok(true);
    }

    /// Returns the number of mints that [who] received.
    readonly fn count(who: principal): uint {
        return mints[who] ?? 0;
    }

    /// Returns the balance of [who].
    readonly fn balance(who: principal): uint {
        return token.balance_of(who);
    }
}
```

The compiler produces [examples/clarity/token.clar](examples/clarity/token.clar):

```clarity
(define-constant OWNER tx-sender)

(define-constant OWNER_ONLY (err u100))

(define-constant ZERO_AMOUNT (err u101))

(define-fungible-token token u1000000)

(define-map mints principal uint)

(define-public (mint (to principal) (amount uint))
  (begin
    (asserts! (is-eq contract-caller OWNER) OWNER_ONLY)
    (asserts! (> amount u0) ZERO_AMOUNT)
    (try! (ft-mint? token amount to))
    (let ((previous (default-to u0 (map-get? mints to))))
      (map-set mints to (+ previous u1))
      (ok true))))

(define-read-only (count (who principal))
  (default-to u0 (map-get? mints who)))

(define-read-only (balance (who principal))
  (ft-get-balance token who))
```

A mistake is reported on the Lucid source, before Clarinet runs:

<!-- lucid program Vault.luc
contract Vault {
    map balances: Map<principal, uint>;

    readonly fn balance(who: principal): uint {
        return balances[who];
    }
}
-->
```text
Vault.luc:5:16: error: return type: `balance` is declared to return uint, but this value is of type uint?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`
 5 |         return balances[who];
   |                ^^^^^^^^^^^^^
```

## Install and build

Requirements: Linux x86-64, Rust 1.100 or later, and [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0) in the `PATH` (the compiler calls it to validate each contract; `CLARINET=/path` or `--clarinet PATH` selects another binary).

```bash
cargo build --release --locked      # produces target/release/lucidc
```

## Quick start

Compile one contract to Clarity (without `-o`, the checked contract is written to standard output):

```bash
./target/release/lucidc examples/Token.luc --contract-name token -o token.clar
```

Compile the nine example contracts as one Clarinet project, described by [lucid.json](lucid.json), and call the token in a console:

```bash
manifest=$(./target/release/lucidc build) &&
  clarinet console -m "$manifest" -e '(contract-call? .clarity-coin get-symbol)'
# (ok "CC")
```

`lucidc new NAME` starts a project from one of these examples, a token, an NFT, a marketplace or a DAO ([Starting a project](docs/project.md#starting-a-project-lucidc-new)). `lucidc build` prints the path of the `Clarinet.toml` it produced, under `build/4.1/`, and writes the Clarity to publish in the `out_dir` of [lucid.json](lucid.json), `examples/clarity/`; `lucidc build --check` checks it without writing anything, and `lucidc check` checks the sources without writing anything nor comparing them. [Building a project](docs/project.md) describes the manifest, dependencies on deployed contracts and the build outputs; the [examples](docs/examples.md) page lists what each example shows. `lucidc fmt` lays out the sources in the one layout of Lucid, and `lucidc fmt --check` checks it ([Formatting](docs/formatting.md)). [Editors](docs/editors.md) describes the language server, `lucidc lsp`, the VS Code extension, its client, the configuration of Neovim and Helix, the tree-sitter grammar of Lucid, and how another editor shows the diagnostics of `lucidc check`.

## Project status

Lucid 0.14.0 targets Clarity 7 at epoch 4.1, its only target. Clarity 7 is active on testnet and activates on mainnet at Bitcoin block 979,500 (SIP-046), expected around December 9, 2026. A Lucid contract can still call contracts deployed in earlier Clarity versions.

The language is before 1.0 and still changes in breaking ways: a removed form is refused with a message that gives the new one, and [docs/migration.md](docs/migration.md) lists the changes. The [changelog](CHANGELOG.md) records each version with its measurements, the last one 0.14.0 (the language server `lucidc lsp`, with diagnostics while typing, hover, go to definition, completion and semantic tokens, the VS Code extension « Lucid for Stacks » as its client, a tree-sitter grammar, a Lucid form for every primitive of Clarity 7, and the Esbee DAO system in the corpus); the [roadmap](PLAN.md) gives the next version, v0.15: the typed interfaces of the contracts a project calls without their source, addresses per network, and adoption.

## Documentation

- [Language guide](docs/README.md): naming, values and types, storage, control flow, errors, lists, asset outflows, contracts, imports and traits, standard library, warnings.
- [Specification](SPEC.md): grammar, typing rules and translation to Clarity.
- [Testing and verification](docs/testing.md): the test suites, the documentation snippets, the coverage matrix, the concordance oracle, mutations and the corpus of real contracts ([provenance](corpus/SOURCES.md), [friction log](corpus/BACKLOG.md)).
- [Contributing](CONTRIBUTING.md): build, verification commands, continuous integration, issues and the invariants every change keeps.
- [Security policy](SECURITY.md): a miscompilation that can lose funds is reported privately; supported versions and scope.

## License

Lucid is licensed under either of

- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- the MIT license ([LICENSE-MIT](LICENSE-MIT)),

at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Lucid by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

The contracts of the corpus keep their own licences, listed in [corpus/SOURCES.md](corpus/SOURCES.md) (MIT licence texts in [corpus/LICENSES/](corpus/LICENSES/)). No binary is distributed: Cargo fetches the Rust dependencies with their own licences.
