# Getting started

This page installs the compiler, `lucidc`, starts a project, builds it into Clarity and checks it. To try Lucid without installing anything, open the [playground](https://bertho-zero.github.io/lucid/playground/): it builds a project with the same compiler in the browser, the templates of `lucidc new` among its examples; Clarinet checks and lints its Clarity as in `lucidc build`, and the Clarinet SDK runs its contracts in a simnet, their arguments and their results written in Lucid. *Download project* gives the project as it stands there, laid out as `lucidc new` writes it.

## Install

`lucidc` is built from source with Cargo, on Linux x86-64, with Rust 1.100 or later from [rustup](https://rustup.rs):

```bash
cargo install --locked --git https://github.com/bertho-zero/lucid --tag v0.17.0 lucidc
```

`lucidc --version` then prints `lucidc 0.17.0`.

## Clarinet

`lucidc` has [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0) validate every contract it writes, so Clarinet must be in the `PATH`: a build fails without it. `--clarinet PATH`, or the `CLARINET` variable, names another binary. Clarinet also does what comes after the build: tests in simnet, the console, deployment plans.

## Start a project

```bash
lucidc new my-token
cd my-token
```

`lucidc new` writes a project to start from, here a SIP-010 token:

- `lucid.json`, the manifest: the contracts of the project, the version of `lucidc` that builds it, and the folder of the published Clarity;
- `src/ClarityCoin.luc`, the token;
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

The [playground](https://bertho-zero.github.io/lucid/playground/) is a project in the browser. lucidc, compiled to WebAssembly, builds it on each change as `lucidc build` builds it; Clarinet's check, built for WebAssembly from its source, validates and lints its Clarity, and the Clarinet SDK for the Web runs its contracts in a simnet, both under the GPL-3.0, their sources on the [licences page](https://bertho-zero.github.io/lucid/licences/). Both load once the compiler has built the project, or by a button when the browser asks to save data.

- **A Clarity contract in Lucid.** *New project*, *Convert a contract…*, takes the id of a deployed contract or its Clarity, pasted, opened or dropped on the page, and converts it as `lucidc import` does, the original beside it: its Clarity tab says *same interface* while it is, and its warnings are lints on the original. Its link, `#convert=SP….name`, converts it again ([In the playground](import.md#in-the-playground)).
- **Your work stays in this browser.** Each example keeps a draft of your changes; *Save as project* copies it into a project of yours, and *New project* starts one: empty, a contract converted, or a deployed contract to call, the last two from a form in place of the project shown, which *Cancel* gives back. A project is renamed and deleted from the bar, *Undo* taking a deletion back; open in two tabs, each shows what the other changes; its calls in the run panel are offered to replay when you come back to it. When the storage of the browser is full, the page says so, and the changes stay in the page until a write succeeds.
- **A link carries the changes**, compressed, up to 8,000 characters, and opens as a new project in another browser. Past that, *Copy link* says so, and *Download* gives the project, laid out as `lucidc new` writes it and pinned to the compiler of the page, which `lucidc build` builds to the same Clarity.
- **A deployed contract** is fetched by your browser from Hiro's API of its network, as `lucidc deps add` fetches it ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)), and *Convert to Lucid*, above a Clarity file, converts it as `lucidc import` does; *Convert all to Lucid*, on the heading *Dependencies*, converts the contract and those that it names, each at its id. *Undo* takes a conversion back. The simnet starts empty, not from the state of the contract on chain.
- **The line under the bar** says what the last action did, or why it did nothing, the whole of a long message in its tooltip. *Problems*, a tab beside *Validate and run*, lists the errors and warnings of lucidc and Clarinet by file and by rule, each place with its line, and `?` to the section of [Warnings](warnings.md) of each warning.
- **The keyboard.** In the editor, Tab indents; Esc, then Tab, leaves it. Shift+Alt+F formats the Lucid file, as `lucidc fmt` does ([Formatting](formatting.md)).

## Where to go next

- **New to Lucid and to Clarity**: [A tour of Lucid](tour.md), then the language pages, from [Contracts](contracts.md).
- **From Solidity or TypeScript**: [Lucid for Solidity and TypeScript developers](guide-solidity.md).
- **From Clarity**: [From Clarity to Lucid](guide-clarity.md), which also brings an existing project over.
- **Auditing a contract**: [Auditing the produced Clarity](guide-audit.md).
- **Deploying**: [Deploying on testnet](testnet.md).
- **Reading real contracts**: the examples of the repository, from a [capped token](../examples/Token.luc) to a [DAO](../examples/Dao.luc).
