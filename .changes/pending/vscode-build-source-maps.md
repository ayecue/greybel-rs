---
ts/greybel-vs: minor
ts/greybel-builder: minor
ts/greybel-builder-web: patch
rs/greybel-builder: minor
---

Builds from VS Code write `.greybel-source-maps.json` into the output folder, as `greybel build` and the MCP `build` do, so the MCP `source_position` tool translates lines of their files back to the source. Builder protocol 1.1's `BuildResult` gains the optional `source_map_index` file.
