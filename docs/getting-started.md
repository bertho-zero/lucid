# Getting started

This page installs the compiler, `lucidc`, starts a project, builds it into Clarity and checks it. To try Lucid without installing anything, open the [playground](https://bertho-zero.github.io/lucid/playground/), which runs the same compiler in the browser ([The playground](#the-playground)).

## Install

`lucidc` is built from source with Cargo, on Linux x86-64, with Rust 1.100 or later from [rustup](https://rustup.rs):

```bash
cargo install --locked --git https://github.com/bertho-zero/lucid --tag v0.20.0 lucidc
```

`lucidc --version` then prints `lucidc 0.20.0`.

## Clarinet

`lucidc` has [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0) validate every contract it writes, so Clarinet must be in the `PATH`: a build fails without it. `--clarinet PATH`, or the `CLARINET` variable, names another binary. Clarinet also does what comes after the build: tests in simnet ([Testing a project](guide-testing.md)), the console, deployment plans.

## Start a project

```bash
lucidc new my-token
cd my-token
```

`lucidc new` writes a project to start from, here a SIP-010 token:

- `lucid.json`, the manifest: the contracts of the project, the version of `lucidc` that builds it, and the folder of the published Clarity;
- `src/ClarityCoin.luc`, the token;
- `src/ClarityCoin.test.luc`, its properties and its invariant ([Properties and invariants](properties.md));
- a README and a `.gitignore`.

`--template nft`, `marketplace` or `dao` starts from another example ([Starting a project](project.md#starting-a-project)).

## Build

```bash
lucidc build
```

`lucidc build` compiles each contract of `lucid.json`, has Clarinet validate them together, and writes the Clarity to publish into `contracts/`, here `contracts/clarity-coin.clar`. It prints the path of the `Clarinet.toml` it generated under `build/` ([Build outputs](project.md#build-outputs)).

## Read the Clarity

Each function becomes the Clarity function you would write by hand. `mint`, in `src/ClarityCoin.luc`:

<!-- lucid context: fungible clarity_coin: Token; const ERR_OWNER_ONLY = err(100); const CONTRACT_OWNER = tx.sender; -->
```lucid
public fn mint(amount: uint, recipient: principal): Result<bool, uint> {
    require(tx.sender == CONTRACT_OWNER, ERR_OWNER_ONLY);
    return clarity_coin.mint(amount, recipient);
}
```

and in `contracts/clarity-coin.clar`:

```clarity
(define-public (mint (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq tx-sender CONTRACT_OWNER) ERR_OWNER_ONLY)
    (ft-mint? clarity-coin amount recipient)))
```

That file is the contract you deploy. [Auditing the produced Clarity](guide-audit.md) shows how to read it against its source.

## Check

`lucidc check` runs every check of `lucidc build`, Clarinet included, and writes nothing: each error stands on its Lucid line ([Checking without writing](project.md#checking-without-writing)).

## Editors

The compiler is also a language server, `lucidc lsp`, which gives errors as you type, hover, completion and formatting. [Editors](editors.md) sets it up in VS Code, Neovim, Helix and other editors.

## The playground

The [playground](https://bertho-zero.github.io/lucid/playground/) is a project in the browser. lucidc, compiled to WebAssembly, builds it as you type, as `lucidc build` does; Clarinet's check validates and lints its Clarity, and the Clarinet SDK runs its contracts in a simnet, their arguments and their results written in Lucid, an error with the name and the doc of its constant. Both are under the GPL-3.0, their sources on the [licences page](https://bertho-zero.github.io/lucid/licences/).

- **Start** from an example, the templates of `lucidc new` among them, or with *New project*: an empty project, or a Clarity contract, by its id or its source, to convert as `lucidc import` does ([In the playground](import.md#in-the-playground)) or, by its id, to call from Lucid.
- **Keep your work.** It stays in this browser: an example keeps a draft of your changes, and *Save as project* makes it a project of yours.
- **Share it.** A link carries the changes, up to 8,000 characters. *Download* gives the project, laid out as `lucidc new` writes it, which `lucidc build` builds to the same Clarity.
- **Call a deployed contract.** *Add dependency* fetches it as `lucidc deps add` does ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)). The simnet starts empty, not from the state of the contract on chain.
- **Read the diagnostics.** *Problems* lists the errors and warnings of lucidc and Clarinet, each at its line, and links each warning to its section of [Warnings](warnings.md).
- **Hover and complete.** The pointer on a name or a squiggle, or Ctrl+K then Ctrl+I at the caret, shows what an [editor](editors.md) shows: the problems there, then the name's declaration, its doc, and the errors that a function returns, with their values. Ctrl+Space, or a `.`, proposes what can be written there.
- **Format.** Shift+Alt+F lays out the Lucid file as `lucidc fmt` does. In the editor, Tab indents; Esc, then Tab, leaves it.

## Where to go next

- **New to Lucid and to Clarity**: [A tour of Lucid](tour.md), then the language pages, from [Contracts](contracts.md).
- **From Solidity or TypeScript**: [Lucid for Solidity and TypeScript developers](guide-solidity.md).
- **From Clarity**: [From Clarity to Lucid](guide-clarity.md), which also brings an existing project over.
- **Testing a contract**: [Testing a project](guide-testing.md), with Vitest and the Clarinet SDK.
- **Auditing a contract**: [Auditing the produced Clarity](guide-audit.md).
- **Deploying**: [Deploying on testnet](testnet.md).
- **Reading real contracts**: the examples of the repository, from a [capped token](../examples/Token.luc) to a [DAO](../examples/Dao.luc).
