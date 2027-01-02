---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
rs/greybel-mcp: minor
---

Rename offers a member's name passed in a call with its map to a function that uses it as a key.

In `replace(Log, "read", @fake)` the function replaces `owner[name]`, so a rename of `Log.read` offers the string, described apart from the uses on receivers of unknown type. `label(Log, "read")` with a function that only shows the text is not included, and neither is a call of a function that isn't known. The MCP tools `find_references` and `rename` list and count these strings separately from possible uses.
