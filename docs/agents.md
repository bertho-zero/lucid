# Agents

`lucidc mcp` gives an agent the documentation and the compiler of its own version as tools, so that it writes Lucid from the pages that match the compiler, and checks each edit; the pages of the site give the same tools to an agent in a browser.

## The tools

`lucidc mcp` is a server of the Model Context Protocol (MCP): the agent's client starts it, and they speak on its standard input and output.

| Tool | What it returns |
|---|---|
| `lucid_docs_search` | The sections of the documentation that answer a query, the first three in full, and the Lucid of a Clarity or Solidity name it holds |
| `lucid_docs_read` | A page or a section in Markdown, or the table of contents |
| `lucid_check` | The diagnostics of `lucidc check` on a project or a contract, each with the address of the section that explains it; the Clarity, on request |
| `lucid_format` | A source in the layout of `lucidc fmt` |
| `lucid_from_clarity` | The files of the Lucid project that `lucidc import` writes from a Clarity contract |
| `lucid_test` | The failures of a project's properties and invariants, as `lucidc test` reports them |

No tool of `lucidc mcp` writes a source file: the agent writes what they return. `lucid_check` takes the files themselves, or the folder of a `lucid.json`. Clarinet 4.3.0 validates the Clarity when the server finds it, as `lucidc check` finds it, and the result says whether it did. `lucid_test` runs Rendezvous, which keeps each failure in `.rendezvous-regressions/` beside `lucid.json`.

## The loop

The server tells the agent how its tools fit together, and `lucidc mcp --instructions` prints what it says:

1. Search the documentation whenever what it needs is not in front of it: Lucid is not written from Clarity, Solidity or Rust.
2. Check after each edit, and fix the errors before going on.
3. Read the section that a diagnostic's `url` names when its message does not say what to write.

A compile error is a result, not a failure of the tool: `ok` is false, and the diagnostics say what to change.

## Adding it to a client

Each client runs `lucidc` from the `PATH` ([installing it](getting-started.md#install)), with no option but `mcp`.

**Claude Code**, for you in the current project; with `--scope project`, in the project's `.mcp.json`, shared with the repository:

```bash
claude mcp add --transport stdio lucid -- lucidc mcp
```

**Codex**, in `~/.codex/config.toml` or a project's `.codex/config.toml`, or with `codex mcp add lucid -- lucidc mcp`:

```toml
[mcp_servers.lucid]
command = "lucidc"
args = ["mcp"]
```

**Cursor**, in a project's `.cursor/mcp.json` or in `~/.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "lucid": { "type": "stdio", "command": "lucidc", "args": ["mcp"] }
  }
}
```

**VS Code**, for Copilot, in `.mcp.json` at the root of the workspace, or in `~/.copilot/mcp-config.json` for every workspace:

```json
{
  "mcpServers": {
    "lucid": { "type": "stdio", "command": "lucidc", "args": ["mcp"], "tools": ["*"] }
  }
}
```

**Gemini CLI**, in the project's `.gemini/settings.json`, or in `~/.gemini/settings.json` with `--scope user`:

```bash
gemini mcp add lucid lucidc mcp
```

**Zed**, in its settings file (`zed: open settings file`):

```json
{
  "context_servers": {
    "lucid": { "command": "lucidc", "args": ["mcp"] }
  }
}
```

## On the site

Each page of the site registers tools with WebMCP, a draft of the W3C's Web Machine Learning Community Group, for the agent of a browser that reads it. They run in the page, on the compiler for WebAssembly and the documentation of the site, each loaded at the first call that needs it.

| Pages | Tools |
|---|---|
| Every page | `lucid_docs_search`, `lucid_docs_read`, `lucid_check`, `lucid_format`, `lucid_from_clarity`, and `lucid_playground_link`, which returns the address of the playground holding the files given |
| The playground | Those, and four tools on the project open there |

| Playground tool | What it does |
|---|---|
| `lucid_playground_read` | Returns the project's files, the file in the editor, its contracts and their functions, and the diagnostics of its last build |
| `lucid_playground_write_file` | Creates or replaces a file of the project, which the browser keeps, and builds it as an edit does |
| `lucid_playground_call` | Calls a function on the simnet, as the run panel does, and returns the result in Lucid |
| `lucid_playground_reset` | Resets the chain, as *Reset chain* does |

The playground shows what the agent does: the editor opens the file written, the run panel shows the call, and the line under the bar names the action, with *Undo* after a write. The files of a project opened from a link, or converted from mainnet, are someone else's code: the tools that return them mark their output as untrusted. The tools read nothing but the page's project and the documentation, and ask the network for nothing but the site's own files.

The built-in browser of ChatGPT's desktop app gives these tools to its agents, ChatGPT Work and Codex. Chrome and Edge test WebMCP in an origin trial, which a site joins with a token of its own; this site has none, so Chrome gives its tools to an agent only once WebMCP is turned on for testing, at `chrome://flags/#enable-webmcp-testing`.

## Without a server

- `lucidc docs search` and `lucidc docs read` give the same documentation on the command line ([Searching the documentation](project.md#searching-the-documentation)).
- The site serves each page in Markdown, which `llms.txt` lists, for an agent that reads the web ([the same section](project.md#searching-the-documentation)).
