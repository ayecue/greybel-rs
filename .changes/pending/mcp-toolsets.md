---
rs/greybel-mcp: minor
rs/greybel-cli: minor
---

`greybel mcp --tools` (or `GREYBEL_MCP_TOOLS`) selects the toolsets the MCP server lists: `code`, `build`, `run`, `session`, `world`, `setup` or `all`. The default is now `code,build,world,setup`, about 6,000 tokens of tool schemas instead of 31,000, so the server fits clients with small context windows; add `--tools all` to list the `run` and `session` tools as before. The server's instructions name the omitted toolsets and how to enable them, `--allow-game` still adds the game tools, and `greybel mcp call` reaches every tool.
