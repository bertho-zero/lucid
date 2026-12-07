# Editors

Lucid sources are `.luc` files. An editor highlights them with the [tree-sitter grammar](#the-tree-sitter-grammar) of the repository, shows the diagnostics of the compiler with [`lucidc check`](#diagnostics-and-formatting-in-any-editor), and formats them with `lucidc fmt -`.

## Diagnostics and formatting in any editor

Two commands of the compiler serve an editor, without writing anything next to the sources:

- **Diagnostics.** `lucidc check --message-format json` checks the project of the `lucid.json` of the current folder (or `--manifest PATH`), and `lucidc check FILE.luc` one contract, as `lucidc build` and `lucidc FILE.luc` compile them, Clarinet included, but writing nothing ([Checking the sources without writing](project.md#checking-the-sources-without-writing-lucidc-check)). Each diagnostic is one JSON object per line on the error output, with its file, its range, its severity and the name of a warning ([Diagnostics as JSON](project.md#diagnostics-as-json)). A check takes about a quarter of a second on the projects of the repository, most of it in Clarinet: run it on save. Without `--message-format json`, each diagnostic starts with `file:line:column: error: message`, or `warning[name]:` for a warning, the form that the error formats of editors and the problem matcher of GitHub Actions read ([Annotations in GitHub Actions](project.md#annotations-in-github-actions)).
- **Formatting.** `lucidc fmt -` reads a source on standard input and writes it formatted on standard output; a source that does not parse gives its error, and an exit status of 1, and nothing on standard output ([Formatting](formatting.md)).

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
