---
rs/typecast-binary: minor
ts/typecast-binary: minor
dotnet/TypecastBinary: minor
rs/typedef-core: minor
ts/typedef-core: minor
dotnet/TypedefCore: minor
rs/duplex-core: major
rs/duplex-macros: major
rs/duplex-ts: major
rs/duplex-cs: major
rs/duplex-driver-http: patch
rs/typecast-core: minor
rs/typecast-stream: minor
ts/typecast-core: minor
ts/typecast-stream: minor
dotnet/TypecastCore: minor
dotnet/TypecastStream: minor
rs/duplex-driver-memory: patch
rs/duplex-driver-stdio: patch
rs/duplex-driver-web: patch
rs/duplex-driver-websocket: patch
ts/duplex-core: major
ts/duplex-driver-http: patch
ts/duplex-driver-stdio: patch
dotnet/DuplexCore: major
rs/typecast-binary-layout: minor
rs/typecast-rs: minor
rs/typecast-ts: minor
rs/typecast-cs: minor
rs/typecast-binary-rs: minor
rs/typecast-binary-cs: minor
rs/typecast-binary-ts: minor
rs/typecast-json-rs: minor
rs/typecast-json-cs: minor
rs/typecast-json-ts: minor
rs/typecast-binary-layout-rs: minor
rs/typecast-binary-layout-cs: minor
rs/typecast-binary-layout-ts: minor
rs/typecast-termbase-rs: minor
rs/typecast-termbase-cs: minor
rs/typecast-termbase-layout: minor
rs/typecast-termbase-greyscript: minor
rs/typedef-schema: minor
rs/duplex-protocol: major
ts/greybel-api-reference-web: patch
ts/greybel-builder: patch
ts/greybel-daemon-client: patch
ts/greybel-documents-host-provider: patch
ts/greybel-io-web: patch
ts/greybel-lsp-web: patch
ts/greybel-runtime: patch
ts/greybel-runtime-client: patch
ts/greyhack-terminal-text: patch
ts/greyhack-terminal-web: patch
ts/greyhack-world-operations: patch
rs/typecast-json: minor
ts/typecast-json: minor
rs/typedef-ts: patch
dotnet/TypecastJson: minor
rs/typecast-termbase: minor
rs/typecast-macros: minor
dotnet/TypecastTermbase: minor
---

New: the `typecast/` workspace (Rust, TypeScript, .NET) converts typedef values to and from binary and JSON and reads records from byte streams, with a codec per language and generators for each (`typecast-core`, `typecast-binary`, `typecast-json`, `typecast-stream`, `typecast-termbase` and the `-rs`/`-ts`/`-cs` generators).

- **JSON:** camelCase fields, absent optional fields, base64 bytes, 64-bit integers as strings, unions as one-entry objects named after the variant. Readers accept what `JSON.parse` accepts, report the path, line and column of an error (an unknown enumeration member lists the members when there are at most 10), can reject unknown fields, and name the bound a value violates. TypeScript's `JsonReader.createFromValue` reads an in-memory value as `JSON.parse` would return it, with errors naming the path only.
- Imported types are written at their own schema's minor (`ImportMinorMapping`).
- **duplex:** channels write their payloads with any codec (`Channel<P, D, C = Binary>`, TypeScript `ChannelOptions.codec`, C# `ChannelOptions.Codec`); frames stay binary and the bytes are unchanged. A client with another codec than its provider can't connect.
- **Upgrade:** duplex-core's `BinaryReader` / `BinaryWriter` (C# `DuplexReader` / `DuplexWriter`) and `Varuint` are typecast-binary's, with verb-first methods (`write_u8`, `read_u8`, `verify_end`; TypeScript `writeU8`, `getBytes`; C# `WriteU8`). `BinaryEncode`, `BinaryDecode`, `BorrowDecode`, `ValidatedEncode` and `ValidatedDecode` are `Encode<Binary>`, `Decode<Binary>`, `BorrowDecode<'de, Binary>`, `ValidatedEncode<Binary>` and `ValidatedDecode<Binary>` (`encode`, `decode`, `decode_ref`, `decode_with_validation`). `InboundBatch`, `OutboundBatch` and `InboundBufferManager` are typecast-stream's `Record`, `OutboundRecord` and `BufferPool`; `Driver::send` takes an `OutboundRecord`. C# `MalformedException` is `Typecast.Binary.Errors.DecodeException`. Code generic over messages adds `OutboundMessage<Binary>` or `InboundMessage<Binary>` bounds.
- `typecast-termbase` encodes typedef values as two printable texts (numbers decimal and comma-separated, then the strings) for channels such as a Grey Hack print, with `@unit_list` fields packed as 15-bit characters and generated Rust, C# and GreyScript codecs. Readers accept only integers and commas in the numbers and report failures with the field path. A nullable value is a presence flag, 1 or 0, followed by the value when present; optional fields are rejected.
- `typecast-termbase` writes line feed, carriage return, BEL, ESC and `~` in a string as `~n`, `~r`, `~a`, `~e` and `~t`, so a printed line carries all its strings; a string's length counts its escaped text, and Rust, C# and GreyScript share this.
- `typecast-termbase` writes at a minor and reads at the minor the data was written at, in Rust, C# and GreyScript: a writer omits the fields of later minors, and a member or variant of a later minor fails with an error naming it, its minor and the writer's (Rust `Error::Unavailable`, C# `EncodeException`); a reader gives the fields its data lacks their fill or default, which termbase requires of a field added after minor 0. A generated GreyScript codec has the fields, members and variants of its own minor (`MINOR`) and decodes only lines of that minor.
- `typecast-termbase` writes `f64` fields as the shortest decimal that reads back as the same double, without an exponent, and reads the forms Grey Hack's `str` prints; Rust, C# and GreyScript share this behavior, and `f32` and fixed-point types remain unsupported.
