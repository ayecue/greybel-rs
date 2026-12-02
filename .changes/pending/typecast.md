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

New: the `typecast/` workspace (Rust, TypeScript, .NET) converts typedef values to and from binary and JSON and reads records from byte streams: `typecast-core` (`Codec`, `Encode<C>`, `Decode<C>`, `BorrowDecode<'de, C>`, `ValidatedEncode<C>`, `ValidatedDecode<C>`, `Envelope`), `typecast-binary`, `typecast-json`, `typecast-stream` (`RecordStream`, `ChunkAssembler`), `typecast-binary-layout`, the generators of each codec and language (`typecast-binary-rs`, `typecast-binary-ts`, `typecast-binary-cs`, `typecast-termbase-rs`, `typecast-termbase-cs`, `typecast-termbase-greyscript`, `typecast-json-rs`, `typecast-json-ts`, `typecast-json-cs`) with what binary and termbase share in `typecast-binary-layout-rs`, `typecast-binary-layout-ts` and `typecast-binary-layout-cs` (`BinaryLayoutCodec`) and the codec-neutral parts in `typecast-rs`, `typecast-ts` and `typecast-cs`, and `typecast-macros` (`include_schema!` with `codecs = [binary, json]`).

- **JSON:** camelCase fields, absent optional fields, base64 bytes, 64-bit integers as strings, unions as one-entry objects named after the variant. Readers accept what `JSON.parse` accepts, report the path, line and column of an error (an unknown enumeration member lists the members when there are at most 10), can reject unknown fields, and name the bound a value violates.
- Imported types are written at their own schema's minor (`ImportMinorMapping`).
- **duplex:** channels write their payloads with any codec (`Channel<P, D, C = Binary>`, TypeScript `ChannelOptions.codec`, C# `ChannelOptions.Codec`); frames stay binary and the bytes are unchanged. A client with another codec than its provider can't connect.
- **Upgrade:** duplex-core's `BinaryReader` / `BinaryWriter` (C# `DuplexReader` / `DuplexWriter`) and `Varuint` are typecast-binary's, with verb-first methods (`write_u8`, `read_u8`, `verify_end`; TypeScript `writeU8`, `getBytes`; C# `WriteU8`). `BinaryEncode`, `BinaryDecode`, `BorrowDecode`, `ValidatedEncode` and `ValidatedDecode` are `Encode<Binary>`, `Decode<Binary>`, `BorrowDecode<'de, Binary>`, `ValidatedEncode<Binary>` and `ValidatedDecode<Binary>` (`encode`, `decode`, `decode_ref`, `decode_with_validation`). `InboundBatch`, `OutboundBatch` and `InboundBufferManager` are typecast-stream's `Record`, `OutboundRecord` and `BufferPool`; `Driver::send` takes an `OutboundRecord`. C# `MalformedException` is `Typecast.Binary.Errors.DecodeException`. Code generic over messages adds `OutboundMessage<Binary>` or `InboundMessage<Binary>` bounds.
- `typecast-termbase` encodes typedef values as text of 15-bit characters (U+4000 to U+BFFF) in the binary codec's layout, for channels that carry only printable text such as a Grey Hack print: values below 16,384 take one character, the presence and Boolean bits of a block of fields pack 15 per character, strings retain their text after a UTF-16 length. `include_schema!` accepts `codecs = [termbase]`; typecast-termbase-rs and typecast-termbase-cs generate it from a layout of 15-bit flag units (`BinaryLayout::with_flag_width`); .NET has `Typecast.Termbase` (`TermbaseReader`, `TermbaseWriter`). typecast-termbase-greyscript's encoders build a command, or one list entry, as a single concatenation when every value fits one character, checked with one condition, and fall back to value-by-value encoding otherwise. `termbase.U` and `termbase.Z` start as functions that create both tables on their first read, so no encoder checks for them and programs read them without a preparation call.
