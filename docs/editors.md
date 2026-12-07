# Editors

Lucid sources are `.luc` files. VS Code has an [extension](#vs-code), « Lucid for Stacks »; other editors highlight them with the [tree-sitter grammar](#the-tree-sitter-grammar) of the repository, show the diagnostics of the compiler with [`lucidc check`](#diagnostics-and-formatting-in-any-editor), and format them with `lucidc fmt -`.

## VS Code

The extension « Lucid for Stacks », [editors/vscode](../editors/vscode/README.md), highlights Lucid sources, the ```` ```lucid ```` blocks of Markdown files and the Clarity of a `clarity` block; shows the errors and warnings of `lucidc check` when a source is saved; formats with `lucidc fmt -`; and continues a `///` doc comment when Enter is pressed. Its version is that of `lucidc`, and it needs `lucidc` 0.14 or later and Clarinet 4.2.0, which it runs and does not ship.

It is not on the Visual Studio Marketplace nor on Open VSX. Install the `.vsix` that each run of the [continuous integration](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml) builds (the artifact `lucid-vscode`, a zip that holds it), or build it from the repository, then install it:

```bash
npm ci --ignore-scripts --prefix editors/vscode
npm run package --prefix editors/vscode -- --out "$PWD/lucid-vscode.vsix"
code --install-extension lucid-vscode.vsix
```

**On save**, it runs `lucidc check --message-format json` on the project of the nearest `lucid.json` (in the folder of the file or above it) when that manifest lists the file in `contracts`, or when the file is a module, which has no `contract`; on the file alone otherwise; and for a module outside any project, it checks its syntax only. The diagnostics of a run replace those of the previous run of the same project or file. A warning has its name as code, linked to [Warnings](warnings.md); an error has the stage that refused it (`syntax`, `names`, `types`, `clarinet`…), the `origin` of its JSON, and a name that names nothing the declaration close to it as related information; the warnings about an unused name fade it. *Lucid: Check* runs the check on the current file, and *Lucid: Show Output* shows what ran.

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder (`${workspaceFolder}/target/release/lucidc` in the repository of Lucid) |
| `lucid.checkOnSave` | `true` | Run `lucidc check` when a source is saved |
| `lucid.checkOnOpen` | `false` | Also run it when a source is opened, once for its project |

The words that Lucid reads by their position are coloured by it: `type` and `state` as keywords where they start a declaration (`state total: uint`), `from` where a path follows it on the line (`from "./Sale.luc"`, `from .coin`), and as names elsewhere (`state.done`, a field `from`), as the compiler reads them since v0.14; the TextMate grammar reads one line at a time, so a `from` whose path is on the next line, which `lucidc fmt` never writes, is coloured as a name. The tree-sitter grammar below reads them by the same positions.

A compiler that cannot be started is reported once, with a button to `lucid.path`. Formatting is *Format Document*; to format on save, `"[lucid]": { "editor.formatOnSave": true }` in the settings. In an untrusted folder, the extension highlights and runs nothing, and `lucid.path` of the workspace is read only once the folder is trusted.

## The language server: `lucidc lsp`

`lucidc lsp` (v0.14) is the language server of Lucid: an editor starts it as a program, `lucidc lsp`, and speaks the Language Server Protocol with it on its standard input and output. It is the compiler itself, of the version that `lucid.path` or the `PATH` gives. It

- checks each `.luc` document while it is typed: every stage of Lucid (the syntax, the imports, the names, the lowering, the types, the warnings) on the text of the editor, saved or not, the other open documents included, Clarinet apart; on the six contracts of the Esbee project, about 25 ms per change;
- runs Clarinet when a document is saved, in the background, as `lucidc check` does (about 0.3 s): its errors and its lints stay until the next save, but those whose text is gone; a save that Lucid refuses runs no Clarinet;
- formats a document, as `lucidc fmt -`.

A document belongs to the project of the nearest `lucid.json`, from its folder up to the folder of the workspace, when that manifest lists it or when it is a module, a file without `contract`; the whole project is checked, its pin applied as `lucidc build` applies it (another version of `lucidc` refuses the project, its error on `lucid.json`), and a module that no contract imports yet for its syntax. A contract that no manifest lists is checked alone, as `lucidc check FILE.luc`; a module alone, for its syntax only. A file with a syntax error shows its syntax errors only, and the other contracts of its project are checked without it. Clarinet is the program of the `CLARINET` variable, or `clarinet` in the `PATH`. Positions are counted in UTF-16, and the text of a document is sent whole on each change.

The VS Code extension becomes its client, and this page gives the configuration of Neovim and Helix, in step 14b-6; until then, the extension runs `lucidc check` on save, as below.

## Diagnostics and formatting in any editor

Two commands of the compiler serve an editor, without writing anything next to the sources:

- **Diagnostics.** `lucidc check --message-format json` checks the project of the `lucid.json` of the current folder (or `--manifest PATH`), and `lucidc check FILE.luc` one contract, as `lucidc build` and `lucidc FILE.luc` compile them, Clarinet included, but writing nothing ([Checking the sources without writing](project.md#checking-the-sources-without-writing-lucidc-check)). Each diagnostic is one JSON object per line on the error output, with its file, its range, its severity and the name of a warning ([Diagnostics as JSON](project.md#diagnostics-as-json)). A check takes about a quarter of a second on the projects of the repository, most of it in Clarinet: run it on save. Without `--message-format json`, each diagnostic starts with `file:line:column: error: message`, or `warning[name]:` for a warning, the form that the error formats of editors and the problem matcher of GitHub Actions read ([Annotations in GitHub Actions](project.md#annotations-in-github-actions)).
- **Formatting.** `lucidc fmt -` reads a source on standard input and writes it formatted on standard output; a source that does not parse gives its errors, and an exit status of 1, and nothing on standard output ([Formatting](formatting.md)).

## The tree-sitter grammar

[editors/tree-sitter-lucid](../editors/tree-sitter-lucid/) holds the grammar of Lucid for [tree-sitter](https://tree-sitter.github.io/tree-sitter/), which Neovim, Helix, Zed and other editors use for highlighting, folding and the structure of a source. It follows the [specification](../SPEC.md#3-core-grammar); its version is that of `lucidc`. The parser is generated and committed (`src/parser.c`, with `src/scanner.c` for nested block comments): an editor builds it from the repository, at a commit, in the folder `editors/tree-sitter-lucid`. The queries are in `queries/`: `highlights.scm`, `injections.scm` (the Clarity of a `clarity` block, for an editor that has a Clarity grammar), `locals.scm`, `tags.scm` and `folds.scm`. The highlighting uses the capture names of nvim-treesitter; Helix and Zed fall back to the prefix they know (`keyword.function` → `keyword`).

The grammar reads what the specification produces, and leaves to `lucidc` the rules it checks once the form is read: a name in camelCase, a misplaced `@name`, a branch that does not end as its neighbours parse without error, and `lucidc check` reports them. The repository checks the grammar against the parser of `lucidc` on each of its `.luc` files ([its README](../editors/tree-sitter-lucid/README.md#testing)).

The configurations below give the values of the grammar to each editor; the continuous integration of Lucid does not try them.

**Neovim**, with [nvim-treesitter](https://github.com/nvim-treesitter/nvim-treesitter) (its `main` branch): register the parser, install it with `:TSInstall lucid`, then copy the files of `editors/tree-sitter-lucid/queries/` into a `queries/lucid/` folder of the runtime path, for example `~/.config/nvim/queries/lucid/`.

```lua
vim.filetype.add({ extension = { luc = 'lucid' } })
vim.api.nvim_create_autocmd('User', {
  pattern = 'TSUpdate',
  callback = function()
    require('nvim-treesitter.parsers').lucid = {
      install_info = {
        url = 'https://github.com/bertho-zero/lucid',
        location = 'editors/tree-sitter-lucid',
      },
    }
  end,
})
vim.api.nvim_create_autocmd('FileType', {
  pattern = 'lucid',
  callback = function() vim.treesitter.start() end,
})
```

**Helix**: in `languages.toml`, the language and its grammar, with `lucidc fmt -` as its formatter; then `hx --grammar fetch` and `hx --grammar build`, and the files of `editors/tree-sitter-lucid/queries/` copied into `~/.config/helix/runtime/queries/lucid/`. `rev` is a commit of the repository.

```toml
[[language]]
name = "lucid"
scope = "source.lucid"
file-types = ["luc"]
roots = ["lucid.json"]
comment-tokens = "//"
block-comment-tokens = { start = "/*", end = "*/" }
indent = { tab-width = 4, unit = "    " }
formatter = { command = "lucidc", args = ["fmt", "-"] }

[[grammar]]
name = "lucid"
source = { git = "https://github.com/bertho-zero/lucid", rev = "COMMIT", subpath = "editors/tree-sitter-lucid" }
```

**Zed** loads a tree-sitter grammar through an extension of its own; Lucid has none yet.

## GitHub

GitHub highlights a file, and a ```` ```lucid ```` block of Markdown, with the grammars of [Linguist](https://github.com/github-linguist/linguist), which adds a language once it is used in many repositories: until then, `.luc` files and the Lucid blocks of this documentation are shown as plain text on GitHub. The repository marks the generated files of the grammar (`src/parser.c`, `src/grammar.json`, `src/node-types.json`) in [.gitattributes](../.gitattributes), so that GitHub folds them in diffs and leaves them out of the language statistics.
