# Editors

Lucid sources are `.luc` files. The compiler is also their [language server](#the-language-server-lucidc-lsp), `lucidc lsp`: VS Code has an [extension](#vs-code), « Lucid for Stacks », its client; [Neovim and Helix](#neovim-and-helix) start it with a few lines of configuration, and highlight Lucid with the [tree-sitter grammar](#the-tree-sitter-grammar) of the repository; another editor can show the diagnostics of [`lucidc check`](#diagnostics-and-formatting-in-any-editor) and format with `lucidc fmt -`.

## VS Code

The extension « Lucid for Stacks », [editors/vscode](../editors/vscode/README.md), highlights Lucid sources, the ```` ```lucid ```` blocks of Markdown files and the Clarity of a `clarity` block; continues a `///` doc comment when Enter is pressed; and is the client of the [language server](#the-language-server-lucidc-lsp) (v0.14): it shows the errors and warnings of Lucid while a source is typed, saved or not, and those of Clarinet when it is saved, formats, and gives the hover of a name, its definition (*Go to Definition*), the outline of a source, the completion of what is typed, the signature of the call being written and the semantic tokens that colour each name by its kind. Its version is that of `lucidc`, and it needs `lucidc` 0.14 or later, and Clarinet 4.2.0 for the diagnostics of Clarinet, which it runs and does not ship. It ships the client of the Language Server Protocol of VS Code, [vscode-languageclient](https://github.com/microsoft/vscode-languageserver-node) 12.0.0 (MIT), and the nine packages it needs (MIT, ISC, BlueOak-1.0.0), not bundled: they are in its package as npm installs them, with their licences.

It is not on the Visual Studio Marketplace nor on Open VSX. Install the `.vsix` that each run of the [continuous integration](https://github.com/bertho-zero/lucid/actions/workflows/ci.yml) builds (the artifact `lucid-vscode`, a zip that holds it), or build it from the repository, then install it:

```bash
npm ci --ignore-scripts --prefix editors/vscode
npm run package --prefix editors/vscode -- --out "$PWD/lucid-vscode.vsix"
code --install-extension lucid-vscode.vsix
```

It starts `lucidc lsp` in the folder of the workspace, with the program that `lucid.path` names, once it has read its version: what the server checks is [below](#the-language-server-lucidc-lsp). A warning has its name as code, linked to [Warnings](warnings.md); an error has the stage that refused it (`syntax`, `names`, `types`, `clarinet`…), the `origin` of its JSON, and a name that names nothing, called or not (v0.15), the declaration close to it as related information; the warnings about an unused name fade it. *Lucid: Restart Server* restarts the server, after a new `lucidc` is built for example, and *Lucid: Show Output* shows its messages. The extension of 14a ran `lucidc check` on save and `lucidc fmt -`; it does no more, and has no other way for a `lucidc` older than 0.14.

| Setting | Default | |
|---|---|---|
| `lucid.path` | `lucidc` | The compiler: a name looked up in the `PATH`, or a path, absolute or relative to the workspace folder (`${workspaceFolder}/target/release/lucidc` in the repository of Lucid) |
| `lucid.clarinetOnSave` | `true` | Run Clarinet when a source is saved (the option `clarinetOnSave` of the server); the diagnostics of Lucid show while it is typed whatever it is |

A change of either setting restarts the server.

The words that Lucid reads by their position are coloured by it: `type` and `state` as keywords where they start a declaration (`state total: uint`), `from` where a path follows it on the line (`from "./Sale.luc"`, `from .coin`), and as names elsewhere (`state.done`, a field `from`), as the compiler reads them since v0.14; the TextMate grammar reads one line at a time, so a `from` whose path is on the next line, which `lucidc fmt` never writes, is coloured as a name. The tree-sitter grammar below reads them by the same positions.

A compiler that cannot be started is reported once, with a button to `lucid.path`, and so is a `lucidc` older than 0.14, which has no `lucidc lsp`; nothing runs then. Formatting is *Format Document*; to format on save, `"[lucid]": { "editor.formatOnSave": true }` in the settings. In an untrusted folder, the extension highlights and runs nothing, and `lucid.path` of the workspace is read only once the folder is trusted.

## The language server: `lucidc lsp`

`lucidc lsp` (v0.14) is the language server of Lucid: an editor starts it as a program, `lucidc lsp`, and speaks the Language Server Protocol with it on its standard input and output. It is the compiler itself, of the version that `lucid.path` or the `PATH` gives. It

- checks each `.luc` document while it is typed: every stage of Lucid (the syntax, the imports, the names, the lowering, the types, the warnings) on the text of the editor, saved or not, the other open documents included, Clarinet apart; on the six contracts of the Esbee project, about 25 ms per change;
- runs Clarinet when a document is saved, in the background, as `lucidc check` does (about 0.3 s): its errors and its lints stay until the next save, but those whose text is gone; a save that Lucid refuses runs no Clarinet; a newer save of the same project or file stops the Clarinet of the previous one (v0.15), whose process is ended and waited for, and Clarinet runs on the newer one; the end of the server stops it too;
- checks again what a file changed on disk concerns (v0.15), when the client watches the files for it: at its start the server asks the client, by a dynamic registration, to watch `**/*.luc`, `**/*.clar` and `**/*.json` (the manifests and the interfaces of the dependencies among them), when the client says it can. A manifest changed, created or deleted places the open documents again in their projects, and a project whose manifest is gone goes with its diagnostics; a file changed checks again the projects and the contracts alone that read it (a source, an import, a dependency, a manifest); a file created or deleted, every project and file, as it may be one that an import or a manifest names. A document open in the editor is read from the editor: its file on disk counts once it is closed. A module typed in the editor also checks again the contracts alone that import it. The VS Code extension watches them; with a client that cannot, a file changed on disk is read at the next change of a document that reads it;
- formats a document, as `lucidc fmt -`;
- shows the hover of a name (v0.14, step 14b-7): its declaration, with its type as the checker infers it, and its doc comment (`///`), that of an imported constant included; for a function of another contract of the project, its signature and its doc comment; for a function of a contract known by its interface (v0.15: a contract that the compiler knows, such as `pox_5.get_pox_info`, a Clarity dependency with its interface beside its source), its declaration in Lucid, `readonly fn get_pox_info(): Result<{ … }, _>`, its results and its fields in Lucid spelling, ready to copy into a type alias, without documentation, which an interface has not; for another definition of a Clarity dependency, the line of its `define-…`; for the standard library (`stx.transfer`, `x.is_some()`, `clarity::name`), the Lucid form of the primitive, its signature when [the registry](../src/primitives.json) gives one, its Clarity name and the version of Clarity that brought it, with a link to [the standard library](stdlib.md), and no text of the documentation of Clarity, which is under the GPL-3.0;
- goes to the definition of a name: a declaration of the file (a definition, a parameter, a binding, a struct, a type alias, a trait); a name imported from a file, to its declaration in that file, through an import of an import; the path of an import, to the file; a contract of the project, to its `contract`; a function or a definition of a contract, in the project or in a Clarity dependency, to the `define-…` of its name in the `.clar` file; a contract that the compiler knows has no source, and its functions no definition;
- gives the outline of a document (its symbols): the contract and its declarations, the fields of a struct, the methods of an interface;
- completes what is typed (v0.14, step 14b-8), from the text before the cursor, which need not parse: after `.`, the members of what stands before it and nothing else, the members of a root (`tx.sender`, `stx.transfer`, the families of `block` and, after `block.info(height).`, their properties), the fields of a struct or a tuple and the methods of a value by its type (`x.is_some()` on an optional only), the methods of a map or a token, the functions of a contract of the project, of a Clarity dependency or of a contract that the compiler knows (v0.15: `pox_5.`, 88 functions; `sbtc_token.`), imported or written `.coin`, with their signatures, results included when the interface gives them, the fields of the result of a function of the contract (`settle(member).epoch`) or of another contract (`pox_5.get_signer_info(manager).`); elsewhere, the names in scope at the cursor (the parameters and the bindings of the block, the definitions of the contract and its imports) and the keywords of the place (those of a statement and the roots in a function, those of a declaration in a contract, `import`, `contract` and the declarations of a module at the top of a file). `.` triggers it; nothing is proposed in a comment or a string;
- gives the signature of the call being written (v0.15): from the text before the cursor, the call whose parenthesis is open, a function of the contract, of another contract (its Lucid source, its interface, or what the compiler knows of it, with the names of its parameters) or of the standard library (its Lucid form, with the types of [the registry](../src/primitives.json) when it gives them), the argument being written highlighted; `(` and `,` trigger it;
- gives the semantic tokens of a document (v0.14, step 14b-9), the kind of each name that the index resolves, in the standard types and modifiers of the protocol, which a theme colours as it colours other languages: a parameter, a binding or a state variable (`variable`), a constant (`variable`, `readonly`), a function, a struct, a type alias (`type`), an interface or an imported trait (`interface`), a contract (`namespace`), the function of another contract that a call names, and from the standard library a member of a root (`tx.sender` as a `property`, `stx.transfer` as a `function`) and a method (`x.is_some()`), with `defaultLibrary`; the name of a declaration with `declaration`. The words of the language, the literals, the comments, the roots and the fields are left to the TextMate grammar. The whole document is sent at once: on BondStaker.luc, the largest contract of the repository (1,662 lines, 1,649 tokens), in under a millisecond, which needs neither a range nor a delta.

A name is resolved as the lowering resolves it ([src/index.rs](../src/index.rs)): the bindings in scope, then the definitions of the contract, `@name` and backticks included; a Rust test checks that both give the same declaration for each name of the contracts of the repository. The hover and the definition answer from the last analysis of the document; while it has a syntax error, from the declarations that parse, without the types, and the outline likewise. The completion answers from the last analysis too; while the line being typed does not parse, from the last analysis in which the file did, the cursor carried back over the edit. The semantic tokens, like the hover, come from the declarations that parse while the file has a syntax error. On the Esbee project, each answers in under a millisecond. The members of a contract without a source (`sbtc_token.get_balance`, `pox_5.get_pox_info`) are known since v0.15, from the interfaces that the compiler knows. References and renaming are for later.

It reads one option of the client, in the `initializationOptions` of its initialization: `{"clarinetOnSave": false}` runs no Clarinet on save; Clarinet runs when the option is absent or `true`, and the server reads no other option.

A document belongs to the project of the nearest `lucid.json`, from its folder up to the folder of the workspace, when that manifest lists it or when it is a module, a file without `contract`; the whole project is checked, its pin applied as `lucidc build` applies it (another version of `lucidc` refuses the project, its error on `lucid.json`), and a module that no contract imports yet for its syntax. A contract that no manifest lists is checked alone, as `lucidc check FILE.luc`; a module alone, for its syntax only. A file with a syntax error shows its syntax errors only, and the other contracts of its project are checked without it. Clarinet is the program of the `CLARINET` variable, or `clarinet` in the `PATH`. Positions are counted in UTF-16, and the text of a document is sent whole on each change.

### Neovim and Helix

Neither editor has a client to install: each starts `lucidc lsp` for the `.luc` files once told how. The configurations below follow the documentation of each editor (that of Neovim 0.11, the book of Helix); neither editor was at hand when they were written, so they were not tried, and the continuous integration of Lucid does not try them. With them, the diagnostics show as the source is typed, and formatting, the hover, the definition, the symbols and the completion are those of the server.

**Neovim** 0.11 or later, with its own client, in `init.lua`: `vim.lsp.config()` declares the server, `vim.lsp.enable()` starts it for the buffers of type `lucid`, in the folder of the nearest `lucid.json`. `vim.lsp.buf.format()` formats the buffer.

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

**Helix**: in `languages.toml`, the server under `[language-server.lucidc]`, its option in `config`, which Helix sends as the `initializationOptions`, and its name in the `language-servers` of the language `lucid`, given with its grammar [below](#the-tree-sitter-grammar). `:format` formats with the server: the language sets no `formatter`, which would take precedence over it.

```toml
[language-server.lucidc]
command = "lucidc"
args = ["lsp"]
config = { clarinetOnSave = true }
```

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

**Helix**: in `languages.toml`, the language, with the [language server](#neovim-and-helix), and its grammar; then `hx --grammar fetch` and `hx --grammar build`, and the files of `editors/tree-sitter-lucid/queries/` copied into `~/.config/helix/runtime/queries/lucid/`. `rev` is a commit of the repository.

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

**Zed** loads a tree-sitter grammar through an extension of its own; Lucid has none yet.

## GitHub

GitHub highlights a file, and a ```` ```lucid ```` block of Markdown, with the grammars of [Linguist](https://github.com/github-linguist/linguist), which adds a language once it is used in many repositories: until then, `.luc` files and the Lucid blocks of this documentation are shown as plain text on GitHub. The repository marks the generated files of the grammar (`src/parser.c`, `src/grammar.json`, `src/node-types.json`) in [.gitattributes](../.gitattributes), so that GitHub folds them in diffs and leaves them out of the language statistics.
