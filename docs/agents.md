# Agents

`lucidc mcp` gives an agent the documentation and the compiler of its own version as tools, so that it writes Lucid from the pages that match the compiler, and checks each edit; the `AGENTS.md` of a project tells an agent the same, and the pages of the site give the same tools to an agent in a browser.

## The tools

`lucidc mcp` is a server of the Model Context Protocol (MCP): the agent's client starts it, and they speak on its standard input and output.

| Tool | What it returns |
|---|---|
| `lucid_docs_search` | The sections of the documentation that answer a query, the first three in full, and the Lucid of a Clarity or Solidity name it holds |
| `lucid_docs_read` | A page or a section in Markdown, or the table of contents |
| `lucid_check` | The diagnostics of `lucidc check` on a project, a contract or a module, each with the address of the section that explains it; the Clarity, on request |
| `lucid_format` | A source in the layout of `lucidc fmt` |
| `lucid_from_clarity` | The files of the Lucid project that `lucidc import` writes from a Clarity contract, given or deployed |
| `lucid_new` | The files of a project that `lucidc new` writes from a template |
| `lucid_test` | The failures of a project's properties and invariants, as `lucidc test` reports them |

No tool of `lucidc mcp` writes a source file: the agent writes what they return. `lucid_check` takes the files themselves, or the folder of a `lucid.json`. Clarinet 4.3.0 validates the Clarity when the server finds it, as `lucidc check` finds it, and the result says whether it did. `lucid_from_clarity` takes the Clarity of a contract, or the id of a deployed one, which it fetches from Hiro's API, or from the node of `api`, with the contracts it calls, as `lucidc import ADDRESS.name` does. `lucid_test` runs Rendezvous, which keeps each failure in `.rendezvous-regressions/` beside `lucid.json`.

## The loop

The server tells the agent how its tools fit together, and `lucidc mcp --instructions` prints what it says:

1. Search the documentation whenever what it needs is not in front of it: Lucid is not written from Clarity, Solidity or Rust.
2. Check after each edit, and fix the errors before going on.
3. Read the section that a diagnostic's `url` names when its message does not say what to write.

A compile error is a result, not a failure of the tool: `ok` is false, and the diagnostics say what to change.

## In a project

`lucidc new` writes an `AGENTS.md` beside `lucid.json`, the file that Codex, Cursor, Claude Code and the other agents read in the folder where they start. It holds the loop above, the command of `lucidc` that does what each tool does, for an agent without the server, and the index of the documentation of the compiler: each page by its id, with the anchors of its sections, which `lucidc docs read storage#maps` reads.

Claude Code reads `AGENTS.md` when the project has no `CLAUDE.md`; a `CLAUDE.md` takes it in with the line `@AGENTS.md`. `lucid_new` returns the files of a project without `AGENTS.md`, whose content an agent with the server has already.

## Adding it to a client

[add-mcp](https://add-mcp.com) writes the configuration of `lucidc mcp` in the format of each client, Claude Code, Codex, Cursor, VS Code, Gemini CLI and Zed among others:

```bash
npx add-mcp "lucidc mcp" -n lucid
```

It finds the clients that the project already configures, and asks which ones to write; `-a cursor` names one, and `-g` writes the configuration of your user rather than that of the project. A client that it does not know starts `lucidc mcp` and speaks to it on its standard input and output. Every client runs `lucidc` from the `PATH` ([installing it](getting-started.md#install)).

### Claude Code

The plugin of this repository gives Claude Code the server, the language server for `.luc` files ([The language server](editors.md#the-language-server)), and the skill `lucid`, which holds what `AGENTS.md` holds:

```text
/plugin marketplace add bertho-zero/lucid
/plugin install lucid@lucid
```

From a shell, `claude plugin install lucid --marketplace bertho-zero/lucid` does both. The plugin runs the `lucidc` of the `PATH`. Its version is that of the release it comes from, and its skill indexes the documentation of that release; `lucidc docs read` gives the table of contents of the `lucidc` installed.

### Claude Desktop

The release of each version holds `lucid.mcpb`, an MCP Bundle of `lucidc mcp` for macOS, Apple silicon and Intel, listed in its `SHA256SUMS`. Opened with Claude Desktop, it installs the server with a `lucidc` of its own, which needs nothing else installed; `lucid_check` validates with Clarinet only where the server finds it.

## On the site

Each page of the site registers tools with WebMCP, a draft of the W3C's Web Machine Learning Community Group, for the agent of a browser that reads it. They run in the page, on the compiler for WebAssembly and the documentation of the site, each loaded at the first call that needs it.

| Pages | Tools |
|---|---|
| Every page | `lucid_docs_search`, `lucid_docs_read`, `lucid_check`, `lucid_format`, `lucid_from_clarity`, `lucid_new`, and `lucid_playground_link`, which returns the address of the playground holding the files given |
| The playground | Those, and seven tools on the project open there |

On a page, `lucid_from_clarity` takes the Clarity of a contract; the playground's `lucid_playground_import` fetches a deployed one.

| Playground tool | What it does |
|---|---|
| `lucid_playground_read` | Returns the project's files, the file in the editor, its contracts and their functions, and the diagnostics of its last build |
| `lucid_playground_open` | Opens a new project, empty or of the files given, a template of `lucidc new` or an example, as the select or a link opens it |
| `lucid_playground_import` | Fetches deployed contracts by their ids: converts one to Lucid or calls it from Lucid in a new project, as *From a Clarity contract…* does; adds one to the project, as *Add dependency* does; or converts them into the project at their ids, all or none, as *Convert all to Lucid* and `lucidc import ID… --into lucid.json` do |
| `lucid_playground_own` | Makes a copy of contracts that the project holds at the ids of deployed contracts its own, deployed from its address, as *Make it mine* and `lucidc own` do |
| `lucid_playground_write_file` | Creates, replaces or deletes a file of the project, which the browser keeps, and builds it as an edit does |
| `lucid_playground_call` | Calls a function on the simnet, as the run panel does, and returns the result in Lucid |
| `lucid_playground_chain` | Resets the chain, or mines empty blocks, as *Reset chain* and *Advance* do |

The playground shows what the agent does: the editor opens the file written, the run panel shows the call, and the line under the bar names the action, with *Undo* after a write, a delete, a dependency added, contracts converted into the project or a contract made yours, and *Back to* the project shown before when the agent opens another. That project stays in the browser, as when the select opens another. The files of a project opened from a link, or converted from mainnet, are someone else's code: the tools that return them mark their output as untrusted. The tools read nothing but the page's project and the documentation, and ask the network for nothing but the site's own files and the contracts that `lucid_playground_import` fetches from Hiro's API.

The built-in browser of ChatGPT's desktop app gives these tools to its agents, ChatGPT Work and Codex. Chrome and Edge test WebMCP in an origin trial, which a site joins with a token of its own; this site has none, so Chrome gives its tools to an agent only once WebMCP is turned on for testing, at `chrome://flags/#enable-webmcp-testing`.

## Without a server

- `lucidc docs search` and `lucidc docs read` give the same documentation on the command line ([Searching the documentation](project.md#searching-the-documentation)).
- The `AGENTS.md` of a project names the command of each tool ([In a project](#in-a-project)).
- The site serves each page in Markdown, which `llms.txt` lists, for an agent that reads the web ([the same section](project.md#searching-the-documentation)).
