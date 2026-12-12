# Lucid

[![CI](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml/badge.svg)](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml)

**[Website](https://bertho-zero.github.io/lucid/) · [Docs](https://bertho-zero.github.io/lucid/docs/) · [Playground](https://bertho-zero.github.io/lucid/playground/) · [Install](#install-and-build) · [Changelog](CHANGELOG.md)**

Lucid is a language for Stacks smart contracts that compiles to Clarity 7: blocks, infix operators, explicit types and early exits, and every read, write and exit is there to find in the contract you publish.

## Example

A capped token that only its deployer can mint, [examples/Token.luc](examples/Token.luc) without its comments:

```lucid
contract Token {
    const OWNER = tx.sender;
    const OWNER_ONLY = err(100);
    const ZERO_AMOUNT = err(101);

    fungible token: Token(max_supply: 1_000_000);
    map mints: Map<principal, uint>;

    public fn mint(to: principal, amount: uint): Result<bool, uint> {
        require(contract.caller == OWNER, OWNER_ONLY);
        require(amount > 0, ZERO_AMOUNT);
        token.mint(amount, to)?;
        let previous = mints[to] ?? 0;
        mints[to] = previous + 1;
        return ok(true);
    }

    readonly fn count(who: principal): uint {
        return mints[who] ?? 0;
    }

    readonly fn balance(who: principal): uint {
        return token.balance_of(who);
    }
}
```

The Clarity that the compiler writes for it, [examples/clarity/token.clar](examples/clarity/token.clar):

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

## Why Lucid

Lucid changes how you write Clarity, not what runs: each form becomes the Clarity you would write by hand, and that file is the contract.

- **The published contract stays readable.** Lucid adds no runtime and no function you did not write: `require(c, ERR)` is `(asserts! c ERR)`, `m[k] = v;` is `(map-set m k v)`, `x?` is `(try! x)`. A name has one spelling in each language, `last_id` and `last-id`.
- **Mistakes are caught before deployment, in Lucid terms.** The compiler checks names and types itself, on the faulty expression, before Clarinet runs:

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

- **Measured, not claimed.** Every primitive of Clarity 7 has a Lucid form, real contracts deployed on mainnet are ported and compared with their originals, and the type checker is compared with Clarinet on every contract the tests compile: [How Lucid is verified](https://bertho-zero.github.io/lucid/docs/verification/) gives the figures of this edition.

## Install and build

[Getting started](https://bertho-zero.github.io/lucid/docs/getting-started/#install) installs `lucidc`, a binary for macOS and Linux (on Windows, in WSL) or built from source with Cargo, and Clarinet 4.3.0, which validates every contract the compiler writes. Then:

```bash
lucidc new my-token                # a project: lucid.json and a token in src/
cd my-token && lucidc build        # its Clarity in contracts/, validated by Clarinet
```

To build from a clone instead: `git clone https://github.com/bertho-zero/lucid && cd lucid && cargo install --locked --path .`, with the Rust that [rust-toolchain.toml](rust-toolchain.toml) pins. [Building a project](https://bertho-zero.github.io/lucid/docs/project/) describes the other commands: `lucidc check`, `lucidc doc`, `lucidc docs`, which searches this documentation, `lucidc fmt`, `lucidc deps`, `lucidc verify`, `lucidc abi diff` and a contract compiled alone. [Properties and invariants](https://bertho-zero.github.io/lucid/docs/properties/) runs the properties of a contract with `lucidc test`. [Importing a Clarity contract](https://bertho-zero.github.io/lucid/docs/import/) turns a Clarity contract into a Lucid project with `lucidc import`, and [The mainnet, imported](https://bertho-zero.github.io/lucid/docs/mainnet/) says what that gives on the contracts of mainnet; `lucidc own` makes a copy of a contract converted at its id the project's own, deployed from your address ([Making a contract yours](https://bertho-zero.github.io/lucid/docs/import/#making-a-contract-yours)). [Editors](https://bertho-zero.github.io/lucid/editors/) sets up the language server, `lucidc lsp`, in Neovim and Helix, and in VS Code, whose extension holds `lucidc` on macOS and Linux. [Agents](https://bertho-zero.github.io/lucid/docs/agents/) adds `lucidc mcp`, the documentation and the compiler as the tools of an agent, to its client, Claude Code, Codex, Cursor or another, with one command; Claude Code takes it with the language server and a skill from the plugin of this repository, `/plugin install lucid --marketplace bertho-zero/lucid`, and each project of `lucidc new` holds an `AGENTS.md` for an agent.

## What Lucid adds, and what it never adds

Lucid adds a syntax, and the tools that check it:

- blocks, infix operators, explicit types and early exits, each the Clarity you would write by hand;
- a type checker that answers before Clarinet, and never refuses a program that Clarinet accepts;
- [warnings](https://bertho-zero.github.io/lucid/docs/warnings/) for code that compiles but often hides a defect, with the lints of Clarinet on the Lucid line;
- doc comments whose names and errors the compiler checks;
- properties and invariants written in Lucid, which `lucidc test` runs with Rendezvous, never published;
- a formatter, `lucidc fmt`, and a language server, `lucidc lsp`.

It never adds a runtime, a hidden call or a guessed default. Scenario tests in simnet, deployment plans and the console stay Clarinet's: `lucidc build` writes the Clarity and the `Clarinet.toml` they use, with the simnet plan of its check ([Testing a project](https://bertho-zero.github.io/lucid/guides/testing/)). [Why Lucid](https://bertho-zero.github.io/lucid/why/) sets each form beside its Clarity, and lists what was proposed and refused.

## Limits

- One target: Clarity 7, at epoch 4.1. It is active on testnet, and on mainnet since Bitcoin block 979,500 (SIP-046). A Lucid contract can still call contracts deployed in earlier versions.
- Clarinet 4.3.0 is required: it validates every contract the compiler writes.
- Before 1.0, the language changes in breaking ways. A removed form is refused, most often with a message that gives the new one, and the [changelog](CHANGELOG.md) records each change.
- Lucid is young: no contract written in it runs on mainnet yet.
- The compiler runs on macOS and Linux, and in WSL on Windows.

## Learn more

- [The documentation](https://bertho-zero.github.io/lucid/docs/), in the repository as [docs/](docs/README.md): the language, the compiler, the guides from Solidity and from Clarity, [testing a project](docs/guide-testing.md), and [how Lucid is verified](docs/verification.md).
- [The playground](https://bertho-zero.github.io/lucid/playground/): the compiler in the browser, with Clarinet's check and the Clarinet SDK.
- [The specification](SPEC.md), the [roadmap](PLAN.md) and the [changelog](CHANGELOG.md).
- [Contributing](CONTRIBUTING.md): the build, the checks that every change passes, and the invariants it keeps. [Security](SECURITY.md): a miscompilation that can lose funds is reported privately.

## License

Lucid is licensed under either of the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license ([LICENSE-MIT](LICENSE-MIT)), at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Lucid by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

The contracts of the corpus keep their own licences, listed in [corpus/SOURCES.md](corpus/SOURCES.md), with their texts in [corpus/LICENSES/](corpus/LICENSES/). [Licences](https://bertho-zero.github.io/lucid/licences/) lists those of what the site serves.
