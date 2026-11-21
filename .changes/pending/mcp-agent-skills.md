---
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-api-reference-web: patch
---

The MCP server bundles six Agent Skills that show an agent which tools to use for a task: `greyscript-coder`, `greyscript-reviewer`, `greyscript-qa`, `greyscript-architect`, `greyhack-assistant` and `greyhack-qa`. It offers them through the MCP Skills extension (`skills/list`, `skills/get`) and as `skill://<name>/…` resources, with rmcp 3.11. `greybel skill install` writes them into `.agents/skills` of the current folder, `~/.agents/skills` with `--global`, or a folder given with `--dir`; installing again replaces the skills greybel wrote, and `--force` also replaces folders of the same name it didn't write.
