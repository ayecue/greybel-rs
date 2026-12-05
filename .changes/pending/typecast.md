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

New: the `typecast/` workspace (Rust, TypeScript, .NET) converts typedef values to and from binary and JSON and reads records from byte streams: `typecast-core` (`Codec`, `Encode<C>`, `Decode<C>`, `BorrowDecode<'de, C>`, `ValidatedEncode<C>`, `ValidatedDecode<C>`, `Envelope`), `typecast-binary`, `typecast-json`, `typecast-stream` (`RecordStream`, `ChunkAssembler`), `typecast-binary-layout`, the generators of each codec and language (`typecast-binary-rs`, `typecast-binary-ts`, `typecast-binary-cs`, `typecast-termbase-rs`, `typecast-termbase-cs`, `typecast-termbase-greyscript`, `typecast-termbase-layout`, `typecast-json-rs`, `typecast-json-ts`, `typecast-json-cs`) with the binary layout in `typecast-binary-layout-rs`, `typecast-binary-layout-ts` and `typecast-binary-layout-cs` (`BinaryLayoutCodec`) and the codec-neutral parts in `typecast-rs`, `typecast-ts` and `typecast-cs`, and `typecast-macros` (`include_schema!` with `codecs = [binary, json, termbase]`).

- **JSON:** camelCase fields, absent optional fields, base64 bytes, 64-bit integers as strings, unions as one-entry objects named after the variant. Readers accept what `JSON.parse` accepts, report the path, line and column of an error (an unknown enumeration member lists the members when there are at most 10), can reject unknown fields, and name the bound a value violates.
- Imported types are written at their own schema's minor (`ImportMinorMapping`).
- **duplex:** channels write their payloads with any codec (`Channel<P, D, C = Binary>`, TypeScript `ChannelOptions.codec`, C# `ChannelOptions.Codec`); frames stay binary and the bytes are unchanged. A client with another codec than its provider can't connect.
- **Upgrade:** duplex-core's `BinaryReader` / `BinaryWriter` (C# `DuplexReader` / `DuplexWriter`) and `Varuint` are typecast-binary's, with verb-first methods (`write_u8`, `read_u8`, `verify_end`; TypeScript `writeU8`, `getBytes`; C# `WriteU8`). `BinaryEncode`, `BinaryDecode`, `BorrowDecode`, `ValidatedEncode` and `ValidatedDecode` are `Encode<Binary>`, `Decode<Binary>`, `BorrowDecode<'de, Binary>`, `ValidatedEncode<Binary>` and `ValidatedDecode<Binary>` (`encode`, `decode`, `decode_ref`, `decode_with_validation`). `InboundBatch`, `OutboundBatch` and `InboundBufferManager` are typecast-stream's `Record`, `OutboundRecord` and `BufferPool`; `Driver::send` takes an `OutboundRecord`. C# `MalformedException` is `Typecast.Binary.Errors.DecodeException`. Code generic over messages adds `OutboundMessage<Binary>` or `InboundMessage<Binary>` bounds.
- `typecast-termbase` encodes typedef values as two texts for channels that carry only printable text, such as a Grey Hack print: the numbers, decimal and comma-separated, and the strings, concatenated. Values are written field by field in recorded order: an integer, `bool` (0 or 1) or enumeration value is one number, a struct its fields, a list its count and its items, a union value its variant index and its fields, a string its UTF-16 length and its text; a list field tagged `@unit_list` (`const tag unit_list on field;`, a list of `u8`, `u16` or `u32`) is its count of characters and its items as 15-bit characters (U+4000 to U+BFFF), one below 16,384. Readers accept only integers and commas in the numbers and report failures with the field path and the union variant (`FieldFailure`, C# `FieldException`), such as `spans[12].u is 0.5, not an integer`. Termbase supports integer, `bool`, string, enumeration, struct, list and union fields without optional or nullable fields, requirements or minors above 0, and the generators reject the others with an error naming the field. `include_schema!` accepts `codecs = [termbase]`; `typecast-termbase-layout` plans the layout that typecast-termbase-rs, typecast-termbase-cs and typecast-termbase-greyscript generate from; .NET has `Typecast.Termbase` (`TermbaseReader`, `TermbaseWriter`). `TermbaseWriter::write_packed_bytes` and `TermbaseReader::read_packed_bytes` carry bytes 15 bits per character. typecast-termbase-greyscript's encoders return a value's numbers, built with one native `join` per value or list entry, and its strings; its decoders split the numbers once and slice the strings by their lengths. `termbase.U` starts as a function that creates its table on the first read.
- `typecast-termbase` supports `f64` fields: written as the shortest decimal that reads back as the same double, without an exponent (`12.5`, `0.30000000000000004`), and read in the forms Grey Hack's `str` prints, an integer, a decimal or the exponent form (`1.234568E+010`, `5.000000E-07`), rounded to the nearest double; another text is `not a number`, one past the finite doubles a range failure, and `NaN` and infinities aren't written. Rust (`TermbaseReader::read_float`, `TermbaseWriter::write_float`) and C# (`ReadF64`, `WriteF64`, `FloatText`) share the cases of `Floats.tsv`. C# reads up to 15 significant digits with a power of ten within ±22 by one exact operation, so Mono's parser, which isn't correctly rounded, reads only longer texts. The GreyScript encoders pass numbers unchanged and the decoders read them with `val`. `f32` and the fixed-point types remain unsupported.
