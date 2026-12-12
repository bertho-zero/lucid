# Agents

`lucidc mcp` gives an agent the documentation and the compiler of its own version as tools, so that it writes Lucid from the pages that match the compiler, and checks each edit.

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

No tool writes a source file: the agent writes what they return. `lucid_check` takes the files themselves, or the folder of a `lucid.json`. Clarinet 4.3.0 validates the Clarity when the server finds it, as `lucidc check` finds it, and the result says whether it did. `lucid_test` runs Rendezvous, which keeps each failure in `.rendezvous-regressions/` beside `lucid.json`.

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

## Without a server

- `lucidc docs search` and `lucidc docs read` give the same documentation on the command line ([Searching the documentation](project.md#searching-the-documentation)).
- The site serves each page in Markdown, which `llms.txt` lists, for an agent that reads the web ([the same section](project.md#searching-the-documentation)).
