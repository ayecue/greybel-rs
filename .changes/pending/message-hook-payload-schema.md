---
rs/greyhack-message-hook-client: major
rs/greybel-source-map: minor
rs/greybel-builder: minor
rs/greybel-runtime: patch
rs/typedef-schema: minor
rs/typedef-rs: patch
ts/greybel-builder: minor
dotnet/GreyHackMessageHook: patch
dotnet/GreyHackTestSupport: none
rs/greyhack-world-missions: none
---

The JSON in the `bytes` fields of the message hook's context messages is declared in the typedef schema `schemas/message-hook/1.0.schema`, and the stored form of a source map (`{"sources", "mappings": [[first, last, source, line], …]}`) in `schemas/source-map/1.0.schema`, which `schemas/message-hook` and `schemas/greybel-build` import. The Rust greyhack-message-hook-client and greybel-source-map types and the message hook's C# types are generated from them, replacing the serde structs of the client and the Newtonsoft classes of the hook; the JSON is unchanged, so released hooks and clients read each other's messages. The hook now reads these payloads with typecast-json, which it compiles from source like typecast's other packages.

`use name M.m;` in a schema reads the kebab-case folder of a snake_case name: `use source_map 1.0;` reads `source-map/1.0.schema`, and a Rust macro names its module `imports = { source_map = … }`.

Upgrade notes for greyhack-message-hook-client: `ContextBreakpoint` is `Breakpoint`; `RuntimeState::variables` and `Context::variables` are a `BTreeMap<String, String>` of each variable's code form instead of a `serde_json::Value`; `Payload::from_json` and `Payload::json` take typecast-json's `Encode<Json>` and `Decode<Json>` values instead of serde ones; `BuildState` and `ScriptType` no longer implement `Serialize`. greybel-builder's `LineMap` moved to greybel-source-map (feature `json`), which converts it with `LineMap::of` and `to_source_map`.
