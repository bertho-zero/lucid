# Lucid for Stacks

[Lucid](https://bertho-zero.github.io/lucid/) is a language for Stacks smart contracts that compiles to readable Clarity. This extension brings its compiler into VS Code: the errors and warnings of Lucid as you type, those of Clarinet when you save, hover, inlay hints, completion, navigation and formatting.

![The hover of a function: its type and its doc comment](screenshots/hover.png)

## Requirements

The extension runs the compiler; it does not ship it.

- **lucidc 0.21**, the version of the extension, in the `PATH`, or named by the setting `lucid.path`.
- **[Clarinet 4.3.0](https://bertho-zero.github.io/lucid/docs/getting-started/#clarinet)** in the `PATH`, which `lucidc` runs to validate a contract when it is saved.

## Installing lucidc

On macOS or Linux (on Windows, in WSL), with Rust 1.100 or later from [rustup](https://rustup.rs):

```bash
cargo install --locked --git https://github.com/bertho-zero/lucid --tag v0.21.0 lucidc
```

`cargo install` puts `lucidc` in `~/.cargo/bin`, which rustup adds to the `PATH`. [Install and build](../../README.md#install-and-build) gives the details, and [Building a project](https://bertho-zero.github.io/lucid/docs/project/) what `lucidc` does.

## What it gives

- **The diagnostics of the compiler while you type**: the errors and warnings of Lucid on the text of the editor, saved or not, at their range, a warning with its name and a link to its documentation, an unused name faded; those of Clarinet when a file is saved.
- **Navigation**: the hover of a name (its declaration, its type, its doc comment; the errors of a function with their values, the value of an error constant and the functions that return it; a primitive of Clarity with a link to the guide of Lucid), *Go to Definition* across the files, the contracts of the project and its Clarity dependencies, and the outline of a source.
- **Inlay hints**: after the return type of a `public` or `readonly` function, the type that Clarity publishes for it when it is another one, `⇒ Result<bool, _>` for a function that never returns an error, with why in its tooltip and in the hover of the function; after the name of a `let` or a `const` written without a type, the type that inference gave it, `: uint`.
- **Completion**: after `.`, the members of a root, the fields and the methods of a value by its type, the functions of a contract with their signatures, those of the boot and sBTC contracts included; elsewhere, the names in scope and the keywords of the place.
- **Signature help**: the parameters of the call being written, the current one highlighted.
- **Formatting**, the one layout of Lucid, as `lucidc fmt`: *Format Document*, and on save if you ask for it (below).
- **Highlighting**, also in the ```` ```lucid ```` blocks of Markdown files and in a `clarity { … }` block, with each name coloured by what it is.
- **Editing**: comments, brackets, indentation, and `///` doc comments continued when you press Enter.

![A warning of Lucid while typing: a token moved from a sender that nothing checks](screenshots/diagnostic.png)

![Completion after a uint: its methods, with their signatures](screenshots/completion.png)

## The language server

The extension is the client of the language server of the compiler, `lucidc lsp`, which it starts in a trusted workspace ([Language server and editors](https://bertho-zero.github.io/lucid/docs/editors/)):

- a `.luc` file is checked as you type, by every stage of Lucid, with the other open files: the whole project of the nearest `lucid.json` when that manifest lists the file or when the file has no `contract`, the file alone otherwise;
- when it is saved, Clarinet checks it in the background, as `lucidc check` does, and its diagnostics stay until the next save;
- a file changed on disk outside the editor (a module, a Clarity dependency, a `lucid.json`) is read again, and the open files that depend on it are checked again.

*Lucid: Restart Server* restarts `lucidc lsp`, after a new `lucidc` is built for example; *Lucid: Show Output* shows its messages.

## Settings

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder; `${workspaceFolder}` stands for that folder |
| `lucid.clarinetOnSave` | `true` | Run Clarinet when a `.luc` file is saved; the diagnostics of Lucid show as you type whatever it is |
| `lucid.inlayHints.published` | `true` | Show the type that a function publishes after its return type, when it is another one |
| `lucid.inlayHints.bindings` | `true` | Show the type of a `let` or a `const` written without one after its name |

A change of any of these settings restarts the server. `editor.inlayHints.enabled` turns every inlay hint off, or shows them only while a key is held. A compiler that cannot be started is reported once, with a button to the setting, and so is a `lucidc` too old to have a language server. To format on save:

```json
"[lucid]": {
    "editor.formatOnSave": true
}
```

## Workspace Trust

In an untrusted folder, sources are highlighted and nothing runs: the extension starts `lucidc` only in a trusted workspace, and `lucid.path` is read from the workspace settings only once the folder is trusted.

## Changes and licence

The extension follows the versions of Lucid, and its changes are in [the changelog of Lucid](../../CHANGELOG.md).

`MIT OR Apache-2.0`, as Lucid. The package holds the client of the Language Server Protocol of VS Code, [vscode-languageclient](https://github.com/microsoft/vscode-languageserver-node) (MIT), and the packages it needs, each with its licence (MIT, ISC, BlueOak-1.0.0). The extension is developed in [editors/vscode](https://github.com/bertho-zero/lucid/tree/main/editors/vscode) of the Lucid repository.
