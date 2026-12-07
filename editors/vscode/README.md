# Lucid for Stacks

[Lucid](https://github.com/bertho-zero/lucid) is a language for Stacks smart contracts that compiles to readable Clarity. This extension gives VS Code its `.luc` sources:

- **Highlighting**, also in the ```` ```lucid ```` blocks of Markdown files, and the Clarity of a `clarity { … }` block.
- **The diagnostics of the compiler on save**: the errors and warnings of `lucidc check`, Clarinet included, at their range, a warning with its name and a link to its documentation, an unused name faded.
- **Formatting** with `lucidc fmt`, the one layout of Lucid: *Format Document*, and on save if you ask for it (below).
- **Editing**: comments (`//`, `/* */`), brackets, indentation, and `///` doc comments continued when you press Enter.

The extension runs the compiler; it does not ship it. Its version is that of `lucidc`, and it needs `lucidc` 0.14 or later, with [Clarinet 4.2.0](https://github.com/stx-labs/clarinet/releases/tag/v4.2.0) in the `PATH`, as `lucidc` does ([Building a project](https://github.com/bertho-zero/lucid/blob/main/docs/project.md)).

## What runs on save

When a `.luc` file is saved, the extension runs `lucidc check --message-format json`, which compiles and validates like `lucidc build` and writes nothing:

- on the project of the nearest `lucid.json`, in the folder of the file or above it, when that manifest lists the file in its `contracts`, or when the file has no `contract` (a module, whose errors come with the contracts that import it);
- on the file alone otherwise;
- for a module outside any project, only its syntax is checked (`lucidc fmt -`).

The diagnostics of a run replace those of the previous run of the same project or file, on every file they name. A check takes about a quarter of a second on the projects of the Lucid repository, most of it in Clarinet. *Lucid: Check* runs it on the current file, *Lucid: Show Output* shows what ran.

## Settings

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder; `${workspaceFolder}` stands for that folder |
| `lucid.checkOnSave` | `true` | Run `lucidc check` when a `.luc` file is saved |
| `lucid.checkOnOpen` | `false` | Also run it when a `.luc` file is opened, once for its project |

A compiler that cannot be started is reported once, with a button to the setting, not at each save. To format on save:

```json
"[lucid]": {
    "editor.formatOnSave": true
}
```

## Workspace Trust

In an untrusted folder, sources are highlighted and nothing runs: the extension starts `lucidc` only in a trusted workspace, and `lucid.path` is read from the workspace settings only once the folder is trusted.

## Licence

`MIT OR Apache-2.0`, as Lucid. The extension is developed in [editors/vscode](https://github.com/bertho-zero/lucid/tree/main/editors/vscode) of the Lucid repository; [Editors](https://github.com/bertho-zero/lucid/blob/main/docs/editors.md) describes it with the other editors.
