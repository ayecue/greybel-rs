---
rs/typecast-binary: major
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
---

New: the `typecast/` workspace (Rust, TypeScript and .NET) converts typedef values to and from binary and JSON, and reads records from byte streams; duplex channels carry their payloads with any of its codecs, their frames staying binary. The bytes duplex writes are unchanged.

**Binary.** The binary encoding of values moved from duplex-core into the new typecast-binary, in Rust, TypeScript and C#. The bytes on the wire are unchanged.

- Rust: `BinaryReader`, `BinaryWriter`, `Varuint`, `CONTINUATION` and `PAYLOAD` are no longer exported by duplex-core; use typecast-binary. Its encoding traits are typecast-core's (see the codecs below). Its `Error` has `Encode(EncodeFailure)`, `Decode(DecodeFailure)` and `Invalid(ValidationError)`; duplex's `DecodeFailure::Value` and `EncodeFailure::Value` carry typecast's failures, writing a value newer than the minor written is `EncodeFailure::Unavailable` (duplex's `Error::Unavailable`), and decoding a value of a type without values is `DecodeFailure::Uninhabited` instead of duplex's `UndeclaredFailure`.
- TypeScript: `BinaryReader` and `BinaryWriter` are no longer exported by duplex-core; use typecast-binary, whose `BinaryReader.findVaruintEnd` finds the end of a varuint. Validation while reading throws typedef-core's `ValidationError`, a version-gated variant or member throws `EncodeError` with `EncodeFailure.Unavailable`; duplex-core turns both into `ChannelError` (`ChannelError.from`). typedef-core adds `Requirement` and `ValidationError`.
- C#: `Duplex.DuplexReader`/`DuplexWriter` became `Typecast.Binary.Read.BinaryReader`/`Typecast.Binary.Write.BinaryWriter`, `Duplex.MalformedException` became `Typecast.Binary.Errors.DecodeException`, `Duplex.Pattern` became `Typedef.Core.Validation.Pattern`; validation throws typedef-core's `ValidationException` and a version-gated value `Typecast.Binary.Errors.EncodeException`, which duplex-core turns into `ChannelException` (`ChannelException.From`). Projects compiling duplex-core's sources into themselves also compile typecast-binary's.
- Generated bindings of every language import typecast-binary.

**Codecs.** Duplex channels write their payloads with any typecast codec instead of binary only. The bytes on the wire are unchanged.

- typecast-core declares `Codec` (a writer, a reader and an error that converts into a `CodecFailure`) and the traits generated values implement per codec: `Encode<C>`, `Decode<C>`, `BorrowDecode<'de, C>`, `ValidatedEncode<C>` and `ValidatedDecode<C>`. `NEWEST_MINOR` is the minor writers use unless an older one is negotiated.
- typecast-binary's `Binary` implements `Codec`, and these traits for `Binary` replace duplex-core's `BinaryEncode`, `BinaryDecode`, `BorrowDecode`, `ValidatedEncode` and `ValidatedDecode`. `write`/`read`/`read_ref`/`read_with_validation` are `encode`/`decode`/`decode_ref`/`decode_with_validation` of the traits above for `Binary`.
- duplex-core's `Channel<P, D, C = Binary>` and generated routers, dispatchers and migrations take the codec as a parameter; frames stay duplex's binary layout. `OutboundMessage<C>`, `InboundMessage<C>`, `InboundNotification<C>`, `ExchangeCodec<C>` and `ProtocolCodec<C>` say which messages and protocols a codec can carry, and `Message`, `NotificationMessage`, `Exchange` and `Protocol` no longer require binary encoding. Code generic over messages adds `OutboundMessage<Binary>` or `InboundMessage<Binary>` bounds.
- A client whose codec differs from its provider's can't connect: the provider can't read its open frame and refuses it as malformed.

**Streams.** Reading records from byte streams and joining the chunks of a split record moved from duplex into typecast, for any codec's envelope. The bytes on the wire are unchanged.

- typecast-core (Rust, TypeScript, C#) declares `Envelope` (`IEnvelope` in C#) with `RecordSpan`, and `StreamError` (`StreamException` in C#).
- typecast-binary's `LengthEnvelope` frames each record with a varuint header of its length, at most four bytes; in TypeScript its `LengthEnvelope.instance` and typecast-json's `NewlineEnvelope.instance` implement `Envelope`.
- typecast-stream's `RecordStream` replaces duplex's `BatchStream`: Rust `RecordStream::<LengthEnvelope>` with `take_remains`/`read`/`process`/`split`/`enclose`, TypeScript `new RecordStream(LengthEnvelope.instance)` with `process`, `RecordStream.split` and `RecordStream.enclose`, C# `new RecordStream(LengthEnvelope.Instance)` with `Process`. Records longer than 64 MiB still fail unless another limit is given; a limit above the longest record the envelope's header frames (`Envelope::MAX_RECORD_BYTES`, `maxRecordBytes`, `MaxRecordBytes`: 2^28 − 1 bytes for `LengthEnvelope`) is lowered to it.
- In Rust, duplex-core's `InboundBatch`, `OutboundBatch` and `InboundBufferManager` are typecast-stream's `Record`, `OutboundRecord` and `BufferPool`; `BufferPool::batch` is `create_record`. `Driver::send` takes an `OutboundRecord`. duplex-core no longer exports them, and its `DecodeFailure::BatchEnd`, `BatchSize` and `BatchLength` are replaced by typecast-core's `StreamError`.
- typecast-stream's `ChunkAssembler` joins the fragments of a duplex channel in all three languages. In Rust, a fragmented frame whose chunks outgrow the length its first chunk declares is now dropped, as TypeScript and C# already did.
- The C# stream driver stops at a `StreamException` instead of a `DecodeException` from the stream, and a C# `RecordStream` drops its buffered bytes after a stream error, as Rust and TypeScript do.

**Binary generators.** The binary layout of types and the Rust, TypeScript and C# code generators of the binary codec moved from duplex into typecast.

- typecast-binary-layout's `BinaryLayout::of(schema, additions)` plans a schema's types (`types()`, `find_type(name)`, `requirements()`); `plan_fields` and `add_patterns_of` plan the structs and patterns of a language built on the schema. `Bit`, `BlockPlan`, `FieldPlan`, `FieldValue`, `FieldsPlan`, `Presence`, `TypePlan`, `TypeContent`, `VariantPlan`, `PayloadPlan` and `MemberPlan` moved there from duplex-protocol.
- duplex-protocol's `Plan` has `layout: BinaryLayout` instead of `types` and `requirements`; the unused `constants` and `ConstantPlan` were removed.
- typecast-rs (`BinaryCodec`, `FieldsCodec`, `BinaryTypeMapper`, `Form`, `RefIdent`) generates `Encode<Binary>`, `Decode<Binary>`, `BorrowDecode<'_, Binary>`, `ValidatedDecode<Binary>` and the `Ref` types as a typedef-rs `RustCodec`; duplex-macros uses it for types and message bodies. Union variants holding a value validate it when the reader validates.
- typedef-schema adds `AdditionTable::EMPTY`.
- typecast-ts (`BinaryCodec`, `BinaryMemberBuilder`, `BinaryStatementBuilder`, formerly duplex-ts's `Codec`) and typecast-cs (`BinaryCodec`, `BinaryStatementBuilder`, `Property`) generate the binary members of TypeScript and C# classes as typedef-ts's `TsCodec` and typedef-cs's `CsCodec`; duplex-ts and duplex-cs use them for types and message bodies. The generated binary members are unchanged.
- typecast-rs, typecast-ts and typecast-cs generate the binary codec of `typedef/fixtures/declarations.schema` into the tests of typecast-binary in each language, which read the values back as they were written.

**TypeScript and C# payload codecs.** TypeScript and C# channels write their payloads with any payload codec instead of binary only, as Rust channels do. The bytes on the wire are unchanged.

- TypeScript: `PayloadCodec` encodes and decodes messages, stream items, responses, failures and the handshake's open, acknowledgement and refusal values into and out of frames; `BinaryPayloadCodec.INSTANCE` is the default and uses the members duplex-ts generates. `ChannelOptions.codec` selects another one. `Message` no longer declares `write` and `IMessage` no longer declares `read`: they are the binary members of generated classes, which no longer mark `write` as `override`. `SegmentCodec` is removed.
- C#: `IPayloadCodec` encodes and decodes messages; `BinaryPayloadCodec.Instance` is the default and `ChannelOptions.Codec` selects another one.
- Generated TypeScript bindings changed only in the missing `override` of message `write`.

**JSON.** typecast-json encodes typedef values as JSON, and typecast-rs generates its codec for declared types.

- `Json` implements typecast-core's `Codec` with `JsonWriter`, which writes compact JSON without newlines, and `JsonReader`, which reads the document's bytes in one pass without building a tree, checks each token it reads or skips, and reports the path, line and column of a value that fails, or the document's first syntax error. Positions are computed only for an error. `NewlineEnvelope` separates JSON records with a newline.
- Fields are camelCase and omitted when optional and unset; nullable values are `null`; 64-bit integers are strings; bytes are base64; enumeration members and union variants are their declared names; a union value is an object with one entry, named after its variant; records are objects keyed by their string or member name. NaN and infinities fail to encode, and numbers beyond their type fail to decode.
- Every reader accepts what `JSON.parse` accepts: a key that appears twice in an object takes its later value, and an integer field reads a number written with a fraction or an exponent when its value is an integer (`1.0`, `1e2`). Readers apply the defaults of absent fields, skip unknown fields, and with validation check each value's requirements where it is.
- typecast-rs's `JsonCodec` generates `Encode<Json>`, `Decode<Json>` and `ValidatedDecode<Json>` for structs, unions and enumerations, `JsonStruct` for structs, whose field table collects the fields in one pass over an object's entries so that `flatten` fields read and write their fields in the containing object, and `JsonKey` for enumerations, which record keys read their members from.

**JSON in TypeScript.** typecast-json for TypeScript encodes typedef values as JSON in the same form as the Rust crate, and typecast-ts generates its codec for declared types.

- `JsonWriter` writes compact JSON; `JsonReader.parse` reads a document with `JSON.parse` and reports the path, line and column of a value that fails, or the document's first syntax error, as `JsonDecodeError` or `JsonValidationError`; positions come from a positional parser that runs only for an error.; `NewlineEnvelope` separates JSON records with a newline.
- Each typedef type has a codec class: `JsonBoolCodec`, `JsonStringCodec`, `JsonCharCodec`, `JsonBytesCodec` (base64), `JsonIntegerCodec`, `JsonWideIntegerCodec` (64-bit integers as strings), `JsonFloatCodec`, `JsonNullableCodec`, `JsonListCodec`, `JsonRecordCodec` (string keys, an object), `JsonMapCodec` (enumeration keys, a map), `JsonDeclarationCodec`, `JsonEnumerationCodec` (members by text) and `JsonRangeCheck`/`JsonLengthCheck`, which check requirements when the reader validates. Writers refuse values their type rules out with `JsonEncodeFailure.OutOfRange`, such as 1.5 for `u8` or a `char` of two characters, and write `-0` with its sign, as Rust and C# do. `JsonValue` has the codecs of the scalar types and creates the others.
- `JsonStruct` writes and reads the object of a struct in one pass over its entries through a field table it builds once; `JsonUnion` writes and reads the single-entry object of a union. `JsonLocation` and `NewlineEnvelope` are classes.
- typecast-ts's `JsonCodec` generates `static readonly jsonFields`, `static readonly jsonStruct`, `writeJson` and `static readJson` for structs, `static readonly jsonUnion`, `writeJson` and `static readJson` for unions with `readJsonVariant` for each variant, and `jsonAdditions` for enumerations with members added after the first minor. `TsRequirementBuilder` writes the requirement arguments and pattern constants both codecs share.
- typedef-core's `ValidationError.describeRequirement` describes a requirement; typedef-ts has `Ts::thunk` for arrow functions without parameters.

**JSON in C#.** typecast-json for C# encodes typedef values as JSON in the same form as the Rust and TypeScript packages, and typecast-cs generates its codec for declared types.

- `JsonWriter` writes compact JSON; `JsonReader.Parse` reads a document in one pass over its text without building a tree, checks each token it reads or skips, and reports the path, line and column of a value that fails, or the document's first syntax error, as `JsonDecodeException` or `JsonValidationException`; `ReadDocument` also fails for content after the value; a string with an unpaired surrogate fails; `NewlineEnvelope` separates JSON records with a newline.
- `JsonValue` has the `IJsonCodec<T>` of every typedef type, with `CreateRangeCheck` and `CreateLengthCheck` checking requirements when the reader validates; records read their keys through `IJsonKeyCodec<K>`: `JsonStringKey`, which checks a key's requirements, or `JsonEnumeration<T>`, which writes members by name.
- typecast-cs's `JsonCodec` generates `WriteJson` and static `ReadJson` for structs, unions and variants, which read an object's entries in one pass through static codec fields, and the `Json` codec of each enumeration. `CsRequirementBuilder` writes the requirement arguments and the `Patterns` class both codecs share.
- typedef-core's `ValidationException.DescribeRequirement` describes a requirement.

**Unknown fields.** JSON readers can reject unknown fields: `JsonReader::with_unknown_field_rejection(true)` in Rust, the `rejectsUnknownFields` option in TypeScript and the `rejectsUnknownFields` parameter of `JsonReader.Parse` in C# make an object entry that isn't a field of its struct or variant fail with "`key` isn't a field of `Name`" at the key, instead of being skipped as a field of a newer minor. Generated readers of structs and variants, unit variants included, check each key in their one pass over the object; TypeScript's `JsonUnion.readUnit` takes the variant's name. In Rust, `JsonReader::with_unknown_record_key_skipping(true)` skips a record entry whose key isn't a member of the key enumeration, such as one of a newer version, instead of failing; `JsonReader::read_record_key` returns `None` for it. Generated TypeScript unions construct their table as `new JsonUnion<Union>(…)`, so that variants with the same fields don't make TypeScript infer one variant's class.

**Bounds.** JSON readers name the bound a value violates: "below the minimum of 1000", "more bytes, items or entries than the 16 allowed". typedef-core gains `Requirement::describe_bound` and `Validation::describe` in Rust, `ValidationError.describeBound` in TypeScript and `ValidationException.DescribeBound` in C#; Rust's `JsonReader::fail_validation` takes the validation and `Error::Invalid` carries the `description`, TypeScript's `failValidation` and C#'s `CreateValidationException` take the bound. Unknown fields of an overlay are reported as fields of the struct it overlays (`TypeDeclaration::message_name`).

**Layout.** The typecast and typedef packages organize their code in one folder per concept in every language: `read/`, `write/`, `values/`, `envelope/` and `encoding/` in typecast, `tags/`, `validation/` and `values/` in typedef-core, and `declarations/`, `binary/`, `json/` and `type_mapper/` in the generators.

- C#: each assembly has its crate's namespace and each folder a segment of it, one type per file: `Typecast.Core.Envelope`, `Typecast.Binary.Read`/`Write`/`Values`/`Envelope`/`Errors`, `Typecast.Json.Read`/`Write`/`Values`/`Envelope`/`Errors`, `Typecast.Stream.Read`, `Typedef.Core.Tags`/`Validation`/`Values`/`Overlays`. Generated C# names the types by these namespaces.
