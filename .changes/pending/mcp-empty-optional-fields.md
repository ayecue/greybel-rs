---
rs/greybel-mcp: patch
---

MCP tools take an empty or blank optional text field, such as `"path": ""` or `"profile": ""`, as absent. Before, a client or model that sent `"path": ""` next to `code` got "Provide exactly one of code or path.", and `"profile": ""` failed as an unknown profile. The source errors now say which of `code` and `path` were given, and a `path` that names no file says that source code goes in `code`.

Every field of every tool has a description, including `call_hierarchy`'s `direction` and `game_setup`'s `action`.
