---
rs/greyhack-world-host: patch
rs/greybel-toolchain: minor
rs/greybel-cli: patch
rs/greybel-source-map: major
rs/greyhack-world-core: patch
rs/greyhack-world: patch
---

The files Greybel stores for itself are declared in typedef schemas and read and written by their generated codecs instead of serde: `worlds.json` (`schemas/world-index`), `toolchains.json` (`schemas/toolchain-index`) and the CLI's `update-check.json` (`schemas/update-check`). `worlds.json` and `update-check.json` keep the format Greybel 3.1 writes and reads, also without indentation; fields a newer version adds are skipped. `toolchains.json` writes `lastUse` in seconds, like the other two, and `Toolchain::last_use` and the daemon's `ToolchainInfo.last_use` are in seconds since the Unix epoch.

The world's `source_map` column is read and written as greybel-source-map's `LineMap` (`LineMap::read`, `LineMap::to_json`), in the same form. Upgrade note for greybel-source-map: the `serde` feature and `SourceMap`'s `Serialize` and `Deserialize` are removed; use `LineMap::of(&map).to_json()` and `LineMap::read(text)?.to_source_map()` (feature `json`).
