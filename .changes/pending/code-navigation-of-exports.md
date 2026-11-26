---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
rs/greybel-mcp: minor
---

The outline lists `export` assignments, enums with their members, `type` statements and assignments inside `switch`. References and the call hierarchy of an exported function include the member accesses of importing files, such as `game.shoot` after `#import game from "game.src"`, and no longer list the code an `export` statement generates. MCP code tools resolve such names, and skip the build output folder. The call hierarchy merges the callers and callees of every program a file belongs to.
