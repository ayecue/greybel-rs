---
rs/typedef-schema: minor
rs/duplex-protocol: major
rs/duplex-macros: major
rs/duplex-ts: minor
rs/duplex-cs: minor
rs/duplex-driver-http: none
rs/duplex-driver-websocket: none
rs/typedef-rs: minor
rs/typedef-ts: minor
rs/typedef-cs: minor
rs/typedef-core: minor
rs/duplex-core: major
rs/typedef-test-support: patch
dotnet/TypedefCore: minor
ts/typedef-core: minor
ts/duplex-core: major
dotnet/DuplexCore: major
ts/duplex-driver-http: none
ts/duplex-driver-stdio: none
ts/duplex-driver-websocket: none
ts/duplex-driver-worker: none
ts/greyhack-terminal-text: patch
ts/greyhack-terminal-web: patch
ts/greyhack-world-operations: patch
duplex/core: none
duplex/api-reference: none
duplex/greyhack-test-support: patch
duplex/language-server: none
duplex/terminal: none
duplex/terminal-text: none
duplex/workbench: none
duplex/world: none
duplex/world-host: none
ts/typecast-binary: minor
dotnet/TypecastBinary: minor
rs/typecast-rs: minor
rs/typecast-ts: minor
rs/typecast-cs: minor
ts/typecast-json: minor
dotnet/TypecastJson: minor
rs/typedef-macros: minor
rs/typecast-macros: minor
rs/greybel-project: patch
rs/typedef-schema-definition: minor
rs/typedef-schema-history: minor
rs/typecast-binary-layout: minor
---

New: the `typedef/` workspace (Rust, TypeScript, .NET) contains the type language extracted from duplex: `typedef-schema` (parser, checks, versions), `typedef-core` runtimes, the declaration generators `typedef-rs`, `typedef-ts` and `typedef-cs`, `typedef-macros` (`include_schema!`) and the `typedef` command.

- **Language:** `.schema` files with structs (`extends`), unions, enumerations, constants and tags; `record<K, V>` with string or enumeration keys; list, record and `{}` struct defaults; `@overlay`, `@kebab_case`, `@lower_case`, `@json_name`; imports `use name [M[.m]] [as alias];`.
- **Struct-typed tags:** a tag's type may be a struct of literal fields, given field by field as `@range(min = -20, max = 20)` or in braces as `@range({ min: 0 })`, a field it doesn't name taking its default; unknown, repeated, missing and mistyped fields are errors at the tag. The history records the value as the map of its field names (format 4, unchanged). Generated metadata gives it as `TagValue::Fields` with `Tag::field` in Rust, a `Dictionary<string, object?>` in C# and an object in TypeScript. A field default of a struct type remains `{}`.
- **History:** a schema or protocol folder is a hand-written `model.schema` / `model.protocol` and a generated `.history`: binary `M.data` per major (format 4, frozen) and `M.notes`. `typedef` and `duplex` run `commit` (a minor for additions, otherwise a major), `lock`, `check`, `diff` and `show` (the git diff driver of `.history/*.data`). Generators read only `.data`; a model edited without `commit` is a compile error. `const tag` declares a versioned tag.
- **Migrations:** a major records renames and conversion rules (fill, map, drop, manual, unavailable) from the responses to `commit`'s questions (`--responses <toml>`); a minor may add a mandatory field with a fill. Generated Rust and TypeScript convert values between majors (`up_x` / `down_x`).
- **duplex:** duplex-protocol and duplex-macros build on typedef-schema, and generated bindings depend on typedef-core. Protocols import schemas, `duplex/core` is a schema, and models declare version statuses (`deprecated 1.0 "note";`, `unsupported 1.0;`). A minor can't rename a type, field, variant or member. duplex-cs: a provider without notifications compiles.
- **C# codec classes:** generated C# types carry only data. Each struct, union, enumeration and duplex message has a static codec class named after it with the members of its codecs, `ProgressCodec.Write(writer, value)` and `ProgressCodec.Read(reader)` for binary, termbase and JSON alike, and a nested class per variant; duplex's `MessageType.Write(message, writer)` writes a message. A variant, message or field may be named `Write` or `Read`, and such a field's property is no longer suffixed `Field`. Callers of `value.Write(writer)`, `Type.Read(reader)`, `value.WriteJson(writer)` and `Type.ReadJson(reader)` call the codec class instead.
- **Upgrade:** `fingerprints.json` and `RELEASE_VERSIONS` are removed: write each released `M.m.protocol` as `model.protocol` in order, from the oldest, and run `duplex commit` and `duplex lock` after each. duplex's type model (`TypeRef`, `Field`, `Value` and the other model types), `Name`, versions and migrations are typedef-schema's (`Definition::schema()`); tag metadata is typedef-core's (`Metadata`, `FieldMetadata::find_by_tag`, `FieldAccess::find_field`). Unity plugins compile typedef-core's and typecast's sources beside duplex-core's.
