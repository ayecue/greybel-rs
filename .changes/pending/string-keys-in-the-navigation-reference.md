---
rs/greybel-mcp: patch
---

The MCP navigation reference says that `rename` changes map keys written as strings.

It still said that keys such as `obj["name"]` aren't renamed. Only keys computed at run time, such as `obj[key]`, need a text search.
