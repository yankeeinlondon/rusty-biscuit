# mqtt-mcp

`mqtt-mcp` is the MCP server of [Observed MQTT](../README.md). It gives an AI agent the same answers as the `mqtt` command, over standard input and output. It only reads, unless you start it with `--allow-control`. Then [you approve each change](../docs/mcp.md#let-an-agent-ask-for-changes) in your MCP host.

```json
{ "command": "mqtt-mcp", "args": [] }
```

Read more: [MCP history for AI agents](../docs/mcp.md), [Security](../docs/security.md).
