# RunLens for Helix

[Helix](https://helix-editor.com) does not support editor plugins. Integration works alongside the editor.

## Usage

### 1. Run the daemon (separate terminal)

```sh
runlens daemon
```

The daemon listens on `ws://127.0.0.1:9876` and records terminal activity, file events, and system calls for the current project.

### 2. Use the CLI from Helix

Helix has no RunLens helper script in this repository. Run the CLI directly
with `:sh`:

| Command | Description |
|---------|-------------|
| `:sh runlens daemon status` | Check daemon status |
| `:sh runlens record start --label "label"` | Start daemon recording |
| `:sh runlens record stop` | Stop daemon recording |
| `:sh runlens list` | List recent sessions |
| `:sh runlens graph critical <session-id>` | Show critical path |

Helix's `:sh` runs shell commands inline without leaving the editor.

### 3. AI integration via MCP

RunLens exposes an MCP (Model Context Protocol) server for AI assistant access:

```sh
runlens mcp
```

Configure your AI tool (Claude Code, etc.) to connect to this stdio endpoint to query sessions, inspect traces, and analyze recordings from within your editor workflow.
