# RunLens for VSCodium

Two ways to use RunLens in VSCodium.

## MCP server

Register `runlens` as an MCP server so the AI features can query recordings:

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

Drop that in your project's `.mcp.json` (or VSCodium's MCP settings) and
reload. The `runlens` tools then appear in chat.

## VS Code extension

VSCodium loads VS Code extensions. Build the vsix from this folder:

```
pwsh scripts/build-codium.ps1
code --install-extension runlens-0.1.0.vsix
```

That gives you the RunLens sidebar and command palette entries.

## Daemon

`runlens daemon` runs the live recorder on `ws://localhost:9876`. Stop it
with Ctrl+C.
