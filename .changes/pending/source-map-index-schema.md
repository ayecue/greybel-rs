---
rs/greybel-builder: minor
ts/greybel-builder: minor
rs/greybel-mcp: patch
---

`.greybel-source-maps.json` is declared in the typedef schema `schemas/greybel-build/1.0.schema`: `{ "ingameDirectory", "files": { path: { "sources", "mappings": [[first, last, source, line], …] } } }`, with each built file's line map in the form the world and the message hook store source maps. greybel-builder's Rust `SourceMapIndex` and `LineMap` and the TypeScript greybel-builder's are generated from it. `SourceMapIndex::find_source_map` returns a file's `SourceMap`, and `LineMap::of` and `to_source_map` convert between the two.
