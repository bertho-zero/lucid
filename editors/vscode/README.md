# Lucid for Stacks

[Lucid](https://github.com/bertho-zero/lucid) is a language for Stacks smart contracts that compiles to readable Clarity. This extension gives VS Code its `.luc` sources:

- **Highlighting**, also in the ```` ```lucid ```` blocks of Markdown files, and the Clarity of a `clarity { … }` block.
- **The diagnostics of the compiler while you type**: the errors and warnings of Lucid on the text of the editor, saved or not, at their range, a warning with its name and a link to its documentation, an unused name faded; those of Clarinet when a file is saved.
- **Formatting**, the one layout of Lucid, as `lucidc fmt`: *Format Document*, and on save if you ask for it (below).
- **Navigation**: the hover of a name (its declaration, its type, its doc comment; a primitive of Clarity with a link to the guide of Lucid), *Go to Definition* across the files, the contracts of the project and its Clarity dependencies, and the outline of a source.
- **Completion**: after `.`, the members of a root, the fields and the methods of a value by its type, the functions of a contract with their signatures, those of the boot and sBTC contracts included; elsewhere, the names in scope and the keywords of the place.
- **Signature help**: the parameters of the call being written, the current one highlighted, for a function of the contract, of another contract or of the standard library.
- **Semantic highlighting**: each name coloured by what it is, a parameter, a constant, a function, a struct, a contract, a primitive of Clarity, on top of the TextMate grammar.
- **Editing**: comments (`//`, `/* */`), brackets, indentation, and `///` doc comments continued when you press Enter.

The extension runs the compiler; it does not ship it. Its version is that of `lucidc`, and it needs `lucidc` 0.14 or later, with [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0) in the `PATH` for the diagnostics of Clarinet, as `lucidc` does ([Building a project](https://github.com/bertho-zero/lucid/blob/main/docs/project.md)).

## The language server

The extension is the client of the language server of the compiler, `lucidc lsp`, which it starts in a trusted workspace ([The language server](https://github.com/bertho-zero/lucid/blob/main/docs/editors.md#the-language-server-lucidc-lsp)):

- a `.luc` file is checked as you type, by every stage of Lucid, with the other open files: the whole project of the nearest `lucid.json` when that manifest lists the file or when the file has no `contract` (a module, whose errors come with the contracts that import it), the file alone otherwise; about 25 ms a change on a project of six contracts;
- when it is saved, Clarinet checks it in the background, as `lucidc check` does (about 0.3 s), and its diagnostics stay until the next save; a newer save stops the check of the previous one;
- a file changed on disk outside the editor (a module, a Clarity dependency, a `lucid.json`) is read again, and the open files that depend on it are checked again: VS Code watches the files for the server;
- *Format Document* formats it in the server.

*Lucid: Restart Server* restarts `lucidc lsp`, after a new `lucidc` is built for example; *Lucid: Show Output* shows its messages.

## Settings

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder; `${workspaceFolder}` stands for that folder |
| `lucid.clarinetOnSave` | `true` | Run Clarinet when a `.luc` file is saved; the diagnostics of Lucid show as you type whatever it is |

A change of either setting restarts the server. A compiler that cannot be started is reported once, with a button to the setting, and so is a `lucidc` older than 0.14, which has no language server. To format on save:

```json
"[lucid]": {
    "editor.formatOnSave": true
}
```

## Workspace Trust

In an untrusted folder, sources are highlighted and nothing runs: the extension starts `lucidc` only in a trusted workspace, and `lucid.path` is read from the workspace settings only once the folder is trusted.

## Licence

`MIT OR Apache-2.0`, as Lucid. The package holds the client of the Language Server Protocol of VS Code, [vscode-languageclient](https://github.com/microsoft/vscode-languageserver-node) (MIT), and the packages it needs, each with its licence (MIT, ISC, BlueOak-1.0.0). The extension is developed in [editors/vscode](https://github.com/bertho-zero/lucid/tree/main/editors/vscode) of the Lucid repository; [Editors](https://github.com/bertho-zero/lucid/blob/main/docs/editors.md) describes it with the other editors.
