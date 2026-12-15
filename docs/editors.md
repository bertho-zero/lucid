# Editors

The compiler is also the language server of Lucid, `lucidc lsp`. VS Code has an extension that starts it, Neovim and Helix start it with a few lines of configuration, and any other editor can run `lucidc check` and `lucidc fmt -`. An agent in the editor takes the compiler and the documentation as tools through `lucidc mcp`, and Claude Code takes the language server too, with the plugin of [Agents](agents.md#claude-code).

## VS Code

The extension « Lucid for Stacks », [editors/vscode](../editors/vscode/README.md), is the client of the language server. It shows the errors and warnings of Lucid as you type, those of Clarinet when you save, and gives the hover, the inlay hints, the definition, the outline, completion, signature help and formatting. It highlights Lucid, also in the ```` ```lucid ```` blocks of Markdown and with the Clarity of a `clarity` block.

Each release attaches its packages: on macOS and Linux, the one of the platform holds `lucidc`, so the extension is all that the editor needs for Lucid, Clarinet apart. Download it, check it against the `SHA256SUMS` of the release, and install it:

```bash
vsix=lucid-vscode-darwin-arm64.vsix    # or lucid-vscode-darwin-x64.vsix, lucid-vscode-linux-x64.vsix, lucid-vscode-linux-arm64.vsix
curl -fsSLO https://github.com/bertho-zero/lucid/releases/download/v0.23.0/$vsix
curl -fsSL https://github.com/bertho-zero/lucid/releases/download/v0.23.0/SHA256SUMS | grep $vsix | shasum -a 256 -c    # Linux: sha256sum -c
code --install-extension $vsix
```

On Windows, with VS Code's WSL extension, the extension runs in WSL: install the package for Linux there, with `code --install-extension` in the shell of WSL. On another platform, `lucid-vscode.vsix` holds no `lucidc`; neither does the `.vsix` that each run of the [continuous integration](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml) builds, in the artifact `lucid-vscode`, nor one built from the repository:

```bash
npm ci --ignore-scripts --prefix editors/vscode
npm run package --prefix editors/vscode -- --out "$PWD/lucid-vscode.vsix"
code --install-extension lucid-vscode.vsix
```

The extension runs the first of these:

1. the `lucidc` that `lucid.path` names, when it is set;
2. the `lucidc` that its package holds;
3. `lucidc` in the `PATH` ([installing it](getting-started.md#install)).

*Lucid: Show Output* says which runs, with its version, as does the status of a `.luc` file. A `lucidc` held by the package that cannot be started is said once, and the one of the `PATH` runs instead. The one it holds is of the version of the extension: a project that [pins](project.md#pinning-the-compiler) another is refused at its pin, in its `lucid.json`, so set `lucid.path` to the `lucidc` of that version. Clarinet 4.3.0 must be in the `PATH` for the diagnostics of Clarinet ([Clarinet](getting-started.md#clarinet)).

| Setting | Default | |
|---|---|---|
| `lucid.path` | empty | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder; empty, the order above |
| `lucid.clarinetOnSave` | `true` | Run Clarinet when a source is saved |
| `lucid.inlayHints.published` | `true` | Show the type that a function publishes after its return type, when it is another one ([below](#the-type-a-function-publishes)) |
| `lucid.inlayHints.bindings` | `true` | Show the type of a `let` or a `const` written without one after its name |

A change of one of them restarts the server. VS Code's own `editor.inlayHints.enabled` turns every inlay hint off, or shows them while a key is held.

A warning links to its section of [Warnings](warnings.md), and an unused name is faded. *Format Document* formats; to format on save, set `"[lucid]": { "editor.formatOnSave": true }`. *Lucid: Restart Server* restarts the server, after a new `lucidc` is built for example. In an untrusted folder, the extension highlights and runs nothing.

In `lucid.json`, the extension completes the keys and the names of the warnings of `allow`, shows what each key does, and marks an unknown key and a value of the wrong form, with the [JSON Schema of the manifest](project.md#the-manifest) that its package holds.

## The language server

`lucidc lsp` speaks the Language Server Protocol on its standard input and output. An editor starts it as a program, and it is the compiler itself, of the version that the editor finds. It:

- checks each `.luc` document as it is typed, saved or not, through every stage of Lucid, with the other open documents;
- runs Clarinet when a document is saved, in the background, as `lucidc check` does;
- checks again what a file changed on disk concerns, a module, a Clarity dependency or a `lucid.json`, when the editor watches the files;
- formats, as `lucidc fmt -`;
- gives the hover of a name: its declaration, its type and its doc comment; for a function, the errors it returns with their values, and for an error constant, its value and the functions that return it, as the reference of the contract gives them ([The reference of a contract](documentation.md#the-reference-of-a-contract)); for a function of another contract, its signature; for a function of a module, its signature as the module declares it, its doc comment and the module; for the standard library, its Lucid form and its Clarity;
- shows types inside the text, as inlay hints: the type that a function publishes when it is not the one it declares ([below](#the-type-a-function-publishes)), and the type of a `let` or a `const` written without one;
- goes to the definition of a name, across the files, the contracts of the project and the Clarity dependencies;
- gives the outline of a document, the completion after `.`, of the names in scope and of what a module declares between the braces of its import, the signature of the call being written, and the kind of each name for its colour.

A document belongs to the project of the nearest `lucid.json` that lists it, as a contract or as a test file, and the whole project is checked, the errors of the manifest included; a contract that no manifest lists is checked alone, as `lucidc check FILE.luc` does, and so is a module that no contract of a project imports. In its `initializationOptions`, a client can pass `{"clarinetOnSave": false}` so that Clarinet does not run on save, and `{"inlayHints": {"published": false, "bindings": false}}` to leave out either kind of inlay hint. The server gives neither references nor renaming.

### The type a function publishes

Clarity gives a function the type of its body, not the return type that Lucid declares, and that type is the interface that other contracts see. Lucid checks that the body fits the declared type, but the two can still differ: by a side that no value constructs, or by a bound narrower than declared. Here `deposit` never returns an error:

```lucid
contract Vault {
    const FEE = 2;
    state total: uint = 0;

    public fn deposit(amount: uint): Result<bool, uint> {
        let net = amount - FEE;
        total += net;
        return ok(true);
    }
}
```

The editor shows what it publishes after the return type, and the types that inference gave, `FEE` a `uint` because it is subtracted from one:

```text
const FEE: uint = 2;
public fn deposit(amount: uint): Result<bool, uint> ⇒ Result<bool, _> {
    let net: uint = amount - FEE;
```

The hover of `deposit` adds `Published: Result<bool, _>` and why: `err(…)` never constructed. The difference is legal, and often what was meant; the hint is there so that the interface is never a surprise. A function that publishes what it declares shows nothing, nor does a private function, which no other contract calls.

| In a hint | Meaning |
|---|---|
| `_` | A side that Clarity could not determine, which any type admits |
| `…` | A part that the type checker leaves to Clarinet |
| `≤` before a type | A part that the type checker only bounds, by that type |

## Neovim and Helix

Neither editor needs a client to install: each starts `lucidc lsp` for the `.luc` files once configured. The configurations below follow the documentation of each editor; they have not been tried in either.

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
vim.lsp.inlay_hint.enable(true)
```

**Helix**, in `languages.toml`: the server, then its name in the `language-servers` of the language `lucid`, which [the tree-sitter grammar](#the-tree-sitter-grammar) declares. `:format` formats with the server.

```toml
[language-server.lucidc]
command = "lucidc"
args = ["lsp"]
config = { clarinetOnSave = true }
```

Neovim shows the inlay hints once `vim.lsp.inlay_hint.enable(true)` is called, as above; Helix with `display-inlay-hints = true` under `[editor.lsp]` in its `config.toml`.

## Any other editor

Two commands serve an editor without a language client, and write nothing next to the sources:

- `lucidc check --message-format json` checks the project of the current folder, and `lucidc check FILE.luc` one contract, Clarinet included: one JSON object per diagnostic, with its file and its range ([Diagnostics as JSON](project.md#diagnostics-as-json)). It takes about a quarter of a second, so run it on save. Without `--message-format json`, each diagnostic starts with `file:line:column: error:`, the form that error parsers read.
- `lucidc fmt -` reads a source on standard input and writes it formatted on standard output; a source that does not parse gives its errors, and nothing on standard output ([Formatting](formatting.md)).

An editor that reads JSON Schemas completes and checks `lucid.json` with the [JSON Schema of the manifest](project.md#the-manifest), `https://bertho-zero.github.io/lucid/schemas/lucid.schema.json`, named in its `"$schema"` or in the editor's settings.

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

Like those of the language server, these configurations follow the documentation of each editor and have not been tried in either.

**Zed** loads a tree-sitter grammar through an extension of its own; Lucid has none.

## GitHub

GitHub shows `.luc` files and ```` ```lucid ```` blocks as plain text: it highlights a language once [Linguist](https://github.com/github-linguist/linguist) adds it, which it does when many repositories use it.
