# Editors

The compiler is also the language server of Lucid, `lucidc lsp`. VS Code has an extension that starts it, Neovim and Helix start it with a few lines of configuration, and any other editor can run `lucidc check` and `lucidc fmt -`.

## VS Code

The extension « Lucid for Stacks », [editors/vscode](../editors/vscode/README.md), is the client of the language server. It shows the errors and warnings of Lucid as you type, those of Clarinet when you save, and gives the hover, the definition, the outline, completion, signature help and formatting. It highlights Lucid, also in the ```` ```lucid ```` blocks of Markdown and with the Clarity of a `clarity` block.

It is not yet on the Visual Studio Marketplace nor on Open VSX. Install the `.vsix` that each run of the [continuous integration](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml) builds, in the artifact `lucid-vscode`, or build it from the repository:

```bash
npm ci --ignore-scripts --prefix editors/vscode
npm run package --prefix editors/vscode -- --out "$PWD/lucid-vscode.vsix"
code --install-extension lucid-vscode.vsix
```

The extension runs the compiler, which it does not ship, and Clarinet 4.2.0 for the diagnostics of Clarinet:

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder |
| `lucid.clarinetOnSave` | `true` | Run Clarinet when a source is saved |

A warning links to its section of [Warnings](warnings.md), and an unused name is faded. *Format Document* formats; to format on save, set `"[lucid]": { "editor.formatOnSave": true }`. *Lucid: Restart Server* restarts the server, after a new `lucidc` is built for example. In an untrusted folder, the extension highlights and runs nothing.

## The language server

`lucidc lsp` speaks the Language Server Protocol on its standard input and output. An editor starts it as a program, and it is the compiler itself, of the version that the editor finds. It:

- checks each `.luc` document as it is typed, saved or not, through every stage of Lucid, with the other open documents;
- runs Clarinet when a document is saved, in the background, as `lucidc check` does;
- checks again what a file changed on disk concerns, a module, a Clarity dependency or a `lucid.json`, when the editor watches the files;
- formats, as `lucidc fmt -`;
- gives the hover of a name: its declaration, its type and its doc comment; for a function of another contract, its signature; for the standard library, its Lucid form and its Clarity;
- goes to the definition of a name, across the files, the contracts of the project and the Clarity dependencies;
- gives the outline of a document, the completion after `.` and of the names in scope, the signature of the call being written, and the kind of each name for its colour.

A document belongs to the project of the nearest `lucid.json` that lists it, and the whole project is checked, the errors of that manifest shown on it at their place; a contract that no manifest lists is checked alone, as `lucidc check FILE.luc` does. The client can pass `{"clarinetOnSave": false}` in its `initializationOptions` so that Clarinet does not run on save. References and renaming are not there yet.

## Neovim and Helix

Neither editor needs a client to install: each starts `lucidc lsp` for the `.luc` files once configured. The configurations below follow the documentation of each editor; they were not tried in either.

**Neovim** 0.11 or later, with its own client, in `init.lua`. `vim.lsp.buf.format()` formats the buffer.

```lua
vim.filetype.add({ extension = { luc = 'lucid' } })
vim.lsp.config('lucidc', {
  cmd = { 'lucidc', 'lsp' },
  filetypes = { 'lucid' },
  root_markers = { 'lucid.json', '.git' },
  init_options = { clarinetOnSave = true },
})
vim.lsp.enable('lucidc')
```

**Helix**, in `languages.toml`: the server, then its name in the `language-servers` of the language `lucid`, which [the tree-sitter grammar](#the-tree-sitter-grammar) declares. `:format` formats with the server.

```toml
[language-server.lucidc]
command = "lucidc"
args = ["lsp"]
config = { clarinetOnSave = true }
```

## Any other editor

Two commands serve an editor without a language client, and write nothing next to the sources:

- `lucidc check --message-format json` checks the project of the current folder, and `lucidc check FILE.luc` one contract, Clarinet included: one JSON object per diagnostic, with its file and its range ([Diagnostics as JSON](project.md#diagnostics-as-json)). It takes about a quarter of a second, so run it on save. Without `--message-format json`, each diagnostic starts with `file:line:column: error:`, the form that error parsers read.
- `lucidc fmt -` reads a source on standard input and writes it formatted on standard output; a source that does not parse gives its errors, and nothing on standard output ([Formatting](formatting.md)).

## The tree-sitter grammar

[editors/tree-sitter-lucid](../editors/tree-sitter-lucid/) is the grammar of Lucid for [tree-sitter](https://tree-sitter.github.io/tree-sitter/), which Neovim, Helix and Zed use for highlighting, folding and the structure of a source. Its parser is generated and committed, so an editor builds it from the repository, at a commit. Its queries are in `queries/`: highlights, injections for the Clarity of a `clarity` block, locals, tags and folds.

The grammar reads what the [specification](../SPEC.md#3-core-grammar) writes, and leaves to `lucidc` the rules it checks after that: a name in camelCase parses, and `lucidc check` reports it.

**Neovim**, with [nvim-treesitter](https://github.com/nvim-treesitter/nvim-treesitter) (its `main` branch): register the parser, install it with `:TSInstall lucid`, then copy the files of `editors/tree-sitter-lucid/queries/` into `~/.config/nvim/queries/lucid/`.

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

**Helix**, in `languages.toml`: the language, with its server, and its grammar at a commit of the repository; then `hx --grammar fetch`, `hx --grammar build`, and the files of `editors/tree-sitter-lucid/queries/` copied into `~/.config/helix/runtime/queries/lucid/`.

```toml
[[language]]
name = "lucid"
scope = "source.lucid"
file-types = ["luc"]
roots = ["lucid.json"]
comment-tokens = "//"
block-comment-tokens = { start = "/*", end = "*/" }
indent = { tab-width = 4, unit = "    " }
language-servers = ["lucidc"]

[[grammar]]
name = "lucid"
source = { git = "https://github.com/bertho-zero/lucid", rev = "COMMIT", subpath = "editors/tree-sitter-lucid" }
```

**Zed** loads a tree-sitter grammar through an extension of its own, which Lucid does not have yet.

## GitHub

GitHub shows `.luc` files and ```` ```lucid ```` blocks as plain text: it highlights a language once [Linguist](https://github.com/github-linguist/linguist) adds it, which it does when many repositories use it.
