# RunLens for VS Code

RunLens records a command's behavior locally and seals it into a hash chain.
In VS Code you can use it through the extension or straight through the MCP
server.

## MCP server

Register `runlens` as an MCP server so Copilot and friends can read recordings:

```json
{
  "mcpServers": {
    "runlens": {
      "command": "runlens",
      "args": ["mcp"],
      "transport": "stdio"
    }
  }
}
```

Put it in `.vscode/mcp.json` (or your user MCP config) and reload the server.

## VS Code extension

Install the bundled vsix:

```
code --install-extension runlens-0.1.0.vsix
```

The extension adds a RunLens sidebar, a status bar entry, and command palette
items. It is early: the surface is a scaffold, and the MCP server is the more
complete path today.

## Daemon

`runlens daemon` runs the live recorder on `ws://localhost:9876`. Stop it
with Ctrl+C.
