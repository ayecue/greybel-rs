# Architecture

Greybel is organized into independent Rust, TypeScript, and .NET workspaces. Each workspace declares its own build and test commands. Local path dependencies connect workspaces without requiring published packages.

## Dependency boundaries

Dependencies point from applications toward libraries:

- `apps/` uses the other projects; no library depends on `apps/`.
- `greybel/` uses `duplex/`, `typecast/`, `typedef/`, `text-mesh/`, `assets/`, `mono/`, and `common/`.
- `assets/` uses `text-mesh/`.
- `duplex/` uses `typecast/`, `typedef/` and `common/`.
- `typecast/` uses `typedef/`.

These boundaries describe library dependencies. The VS Code extension packages the WebAssembly programs and downloads the native toolchain after the user approves it; development builds use the same store: `make install-toolchain` installs a checkout's programs as `dev/<branch>`, which a development extension and `greybel` request instead of a version.

Rust uses Cargo workspace dependencies, TypeScript uses pnpm links, and .NET uses `Directory.Build.props`.

## Applications

| Application | Purpose |
|---|---|
| `apps/rs/greybel-cli` | `greybel` command-line build, import, execution, REPL, web UI, and MCP commands. |
| `apps/rs/greybel-lsp-stdio` | `greybel-lsp` language server over standard input and output. |
| `apps/rs/greybel-daemon` | `greybel-daemon`: the machine's daemon, which starts the runtimes, builders and world servers of every client and relays their protocols. |
| `apps/rs/greybel-runtime-stdio` | `greybel-runtime`: runtime and debugger, a task of the daemon. |
| `apps/rs/greybel-builder-stdio` | `greybel-builder`: builder and importer, a task of the daemon. |
| `apps/rs/greybel-doctor-stdio` | `greybel-doctor`: the doctor's checks and fixes and the game setup for editors, a task of the daemon. |
| `apps/rs/greyhack-world-server` | `greyhack-world-server`: Grey Hack world server over TCP, a service of the daemon per seed. |
| `apps/ts/greybel-vs` | Desktop and web VS Code extension. |
| `apps/ts/greybel-editor-web` | Browser editor. |
| `apps/ts/greybel-api-reference-site` | API reference and scripting guide. |
| `apps/rs/greyhack-setup-wizard` | `greyhack-setup`: Grey Hack setup in a window or on the command line. |
| `apps/rs/greybel-editor-service` | The editor service that stores the projects the web editor saves and greybel-vs shares. |
| `apps/ts/greybel-home-site` | The main.greyscript.org home page. |

Each application has its own version and release. Rust application binaries are built with `apps/rs/Cargo.lock`.

## Language libraries

The main Rust libraries live in `greybel/rs`.

| Component | Projects | Responsibility |
|---|---|---|
| Language frontend | `greybel-core`, `greybel-core-macros`, `greybel-symbols` | Lexing, parsing, AST storage, dialect rules, and language symbols. |
| Documents and projects | `greybel-documents`, `greybel-project` | Incremental document state, imports, `greybel.json` (types and JSON codec generated from the typedef schema `schemas/greybel`), profiles, builds, and runs. |
| Document providers | `greybel-documents-fs-provider`, `greybel-documents-memory-provider`, `greybel-documents-host-provider` | Read files from disk, memory, or an editor through the documents protocol. |
| Transpilation | `greybel-transpiler`, `greybel-bundler` | Default, minified, and formatted output; dependency bundling and installer generation. |
| Execution | `greybel-interpreter`, `greybel-interpreter-macros`, `greybel-runtime` | Bytecode compilation, VM execution, native functions, debugging, and editor runtime services. |
| Intrinsics and metadata | `greybel-ms-intrinsics`, `greyscript-intrinsics`, `miniscript-meta`, `greyscript-meta`, `meta-utils` | Language APIs, emulated Grey Hack behavior, and API metadata. |
| Static analysis | `greybel-type-analyzer` | Types, diagnostics, completion, hover, signatures, definitions, and references. |
| Language services | `greybel-lsp`, `greybel-mcp` | LSP request handling and MCP tools. |
| Build services | `greybel-builder` | Editor builds, imports, transformations, and optional in-game deployment. |
| Deployment | `greybel-deploy` | The deploy script (GreyScript, with the decoder generated from `schemas/deploy`) that writes builds, imports and run assets into Grey Hack as the player, and the command sessions the message hook and the simulator run it with. |
| Daemon | `greybel-daemon-server`, `greybel-daemon-client`, `greybel-daemon-web`, `greybel-toolchain` | The daemon over a platform (machine: loopback port, token, processes, toolchain store; web: a worker whose host starts program workers), connecting to it, programs reporting to it, and toolchain versions. On a machine, `LockFile` (`flock` on Unix, `LockFileEx` on Windows) implements `<port>.start.lock`, which serializes client starts, and `<port>.run.lock`, which identifies the running daemon through `DaemonRun`. `DaemonStart` in `greybel-daemon-client` coordinates daemon starts for the CLI, MCP, runtime, builder and world clients, and for `greybel-daemon start`, which VS Code runs. It uses the run lock to prevent duplicate daemons and distinguishes a daemon that does not accept connections from one that does not respond to a daemon-host connection within 10 s. |
| Health check | `greybel-doctor` | The checks of `greybel doctor` (programs, toolchain store, daemon, Grey Hack's setup, the message hook's connection, with the report types generated from `schemas/doctor`) and their fixes, for the CLI, the setup wizard and MCP, and the doctor protocol's server, which the daemon's `greybel-doctor` task runs for VS Code. |
| Program clients | `greybel-runtime-client`, `greybel-builder-client` | The editor side of a runtime or builder the daemon starts, on their protocols only: runs, debugging, terminals, builds, world service descriptions. |
| Browser services | `greybel-lsp-web`, `greybel-runtime-web`, `greybel-builder-web` | WebAssembly workers and their TypeScript clients. |
| Input and output | `greybel-io`, `greybel-io-terminal`, `greybel-io-web` | Program input, output batching, terminal I/O, and browser I/O. |
| API reference | `greybel-api-reference`, `greybel-api-reference-web` | Searchable API sections, Markdown descriptions, links, and highlighted examples. |
| Source maps | `greybel-source-map` | Map generated lines to source files and lines. |

TypeScript packages live in [`greybel/ts`](../greybel/ts/README.md). They include browser clients, terminal rendering, TextMate grammars, and WebAssembly host integration.

## Grey Hack components

The world crates are listed in layer order: base behavior and infrastructure, core, the twelve domains, the composition root, and finally the server.

| Component | Responsibility |
|---|---|
| `greyhack-behaviour` | Pure game rules, formulas, limits, validations, and deterministic algorithms. |
| `greyhack-world-storage` | Database connections, transactions, schemas, migrations, and SQL helpers. |
| `greyhack-world-programs` | Program trees, the tree pool, object tables, and tree-local state. |
| `greyhack-world-effects` | Ordered events, typed waiting work, generic routine kinds, persistent scheduling, and due-work ordering. |
| `greyhack-world-modules` | Module registration, lazy services, and capabilities. |
| `greyhack-world-router` | The world protocol, driver-independent route table, and dispatch. |
| `greyhack-world-core` | Shared world state and clock, computers, file systems, networks, and their routes. |
| `greyhack-world-economy` | Banks, coins, wallets, mining, payments, and the order-book market. |
| `greyhack-world-npcs` | People, jobs, schedules, and mail. |
| `greyhack-world-guilds` | Guilds, companies, the Crown leaderboard, and CrownShield. |
| `greyhack-world-traces` | Active and passive administrator traces and player strikes. |
| `greyhack-world-services` | Apt repositories and computer-service installation and control. |
| `greyhack-world-intrusion` | Cryptography, sniffers, floods, and their waiting work. |
| `greyhack-world-smart-devices` | Smart appliances, traffic cameras, CCTV, and traffic state. |
| `greyhack-world-libraries` | Library generation, versions, exploits, debugging, shops, and updates. |
| `greyhack-world-shell` | Shells, program launches, source builds, and connections. |
| `greyhack-world-missions` | Mission definitions, configuration, and deterministic mission building. |
| `greyhack-world-creation` | Network generation, mission placement, and administrator restores. |
| `greyhack-world-player` | Player accounts, CTF, mission offers, and game over. |
| `greyhack-world` | Composition root for module assembly, world creation and loading, and object composition. |
| `greyhack-world-operations` | Shared-world server, cycles, budgets, ticks, deferred jobs, and program lifecycle. |
| `greyhack-world-operations-web` | WebAssembly worker adapter for the shared-world server. |
| `greyhack-terminal-text` | Grey Hack rich text rendered as terminal output. |
| `greyhack-terminal-web` | Browser terminal layout, meshes, and WebGL rendering; without WebGL2 the worker draws the terminal in software with `text-mesh-raster`, as the MCP screenshots do. |
| `greyhack-script-window` | The page side of script windows (`create_window`): the game's ops, the client's event, focus and input rules, the Unity layout, a display list, a software raster with `text-mesh-raster`, a text dump and `CensorAddress`. |
| `greyhack-script-window-web` | The script window core for web pages, through wasm-bindgen. |
| `greyhack-message-hook-client` | Client for the Grey Hack message-hook plugin. |
| `greyhack-setup` | Game discovery and the setup of BepInEx, the message hook and its port, with the `setup` command line. |
| `greybel/dotnet/greyhack-message-hook` | BepInEx plugin that connects external tools to Grey Hack. |
| `greybel/dotnet/greyhack-test-support` | Headless game and test-plugin infrastructure. |
| `greybel/dotnet/greyhack-util` | Contract, asset, and protocol extraction and generation. |
| `greybel/dotnet/greyhack-browser` | BepInEx plugin that renders Grey Hack's in-game browser pages with Ultralight, through the `greyhack-browser-bridge` renderer. |

See [Grey Hack integration](greyhack-integration.md) and [Headless game testing](game-testing.md).

## Duplex

Duplex multiplexes versioned request/response and streaming protocols over a transport.

| Project | Responsibility |
|---|---|
| `duplex-protocol` | Parse protocols on top of typedef-schema, check the compatibility of their messages and handshake on top of typedef's type comparison, and build generator plans. |
| `duplex-core` | Channels, messages, streams, batching, routing, security, and connection lifetime. Frames are duplex's own binary layout; the payloads in them (messages, responses, stream items, failures, open/acknowledgement/refusal values) are written with the codec a channel is created with, `Channel<P, D, C = Binary>`, so duplex works with any typecast `Codec`. TypeScript and C# channels take a `PayloadCodec` (`IPayloadCodec` in C#) in their options, `BinaryPayloadCodec` by default. |
| `duplex-macros` | Generate Rust bindings: typedef-rs declarations with typecast-binary-layout-rs's codec for `Binary`, then message bodies, peers and migrations. |
| `duplex-ts` | Generate TypeScript bindings: typedef-ts declarations with typecast-binary-layout-ts's codec for `Binary`, then message bodies and protocol APIs. |
| `duplex-cs` | Generate C# bindings: typedef-cs declarations with typecast-binary-layout-cs's codec for `Binary`, then message bodies and protocol APIs. |
| `duplex-driver-*` | In-memory, worker, stdio/TCP, HTTP, and WebSocket transports. |
| `duplex-tokio` | Shared Tokio scheduling, acceptance, and read gating. |
| `duplex-test-support` | Manual scheduling, in-memory transports, fixtures, and conformance services. |

The [duplex specification](../duplex/SPEC.md) defines runtime behavior. [Protocol definitions](../protocols/README.md) defines the declaration language and versioning rules. Language-specific usage is documented in [`duplex/ts`](../duplex/ts/README.md) and [`duplex/dotnet`](../duplex/dotnet/README.md).

## Typedef

Typedef is the type language duplex protocols are written in: structs, unions, enumerations, constants and tags, in `.schema` files of their own or inside a protocol definition.

| Project | Responsibility |
|---|---|
| `typedef-schema-definition` | Parse and check `.schema` files; `SchemaParser` and `SchemaCheck` parse and check the types of languages built on it, such as duplex definitions. `TypeShape` resolves a type reference, `RequirementTable` contains what a schema's values are validated against, and `Name` converts names between cases. `Version`, `AdditionTable` and migration rule data live beside the model because `Field::fill` contains a `FillSource`. `Schema::parse` rejects imports; `Schema::parse_in` resolves them through the crate's `ImportResolver` trait without file I/O. `use typedef 1.0;` declares generator tags such as `@overlay`, whose generated `apply(original)` applies an overlay's changes. |
| `typedef-schema-history` | Read and write `.history` folders without a typecast dependency. `HistoryDefinition` exposes a definition's entries and newest-version footer; `SchemaEntryReader` and `SchemaEntryWriter` construct and record schema models. `MajorData` reads and writes the frozen format 4 `M.data`: a `TDH` header, length-delimited record and footer regions, typed literal data, codec-neutral fields, and a reserved encoding revision in each hashed record header. A byte-level change requires a format 5 converter, and golden fixtures reject drift. FNV-1a hash chains link each record to its predecessor. `HistoryFolder` verifies and replays records; `MajorChangelog` generates `M.notes` for every commit and lock. |
| `typedef-schema` | The interface and compatibility facade, re-exporting the definition and history crates. `SchemaLibrary` implements `ImportResolver` by loading only root and transitive `.data` files and resolves `use name;`, `use name M;` and `use name M.m;` imports. After loading, it hashes raw root/imported model bytes with normalized line endings and rejects uncommitted edits with the exact commit command; it never parses those bytes. `VersionHistory` constructs every locked or open version directly from replayed entries and footers, derives addition minors from patches, and applies recorded migrations without reparsing source or rerunning semantic comparison. `DefinitionHistory`, `TypeComparison` and `VersionedDefinition` parse the current model only for commit/check, compare it with the newest locked version, and commit and lock versions. The `typedef` command (`typedef-cli`) and the `duplex` command (`duplex-cli`) run `status`, `commit`, `lock`, `check`, `diff` and `show`. A major's first version records `VersionMigration` from `MigrationSurvey` responses; a minor can record constant, copy or exhaustive map fills for mandatory additions. Generated decoders apply `Field::fill` when a minor block or JSON key is absent. `TypeMigration` pairs items of consecutive majors and decides which conversions are automatic, hand-written or unavailable. |
| `typedef-rs` | Generate Rust declarations of typedef types: structs, enums and constants with derives, `Default`, validation and tag metadata. `RustDeclarationBuilder` writes them, and a codec adds its implementations to each type through `RustCodec`, as duplex-macros adds the binary codec. `RustMigrationBuilder` generates the conversions between two majors as trait methods `up_x`/`down_x` returning `Result<_, MigrationError>`, with a body when the conversion is automatic. |
| `typedef-macros` | `include_schema!("$SCHEMAS/name", major = 1)` declares the typedef-rs declarations of the newest minor of a major of a `.schema` folder, read through typedef-rs' `DefinitionFolder`, and makes Cargo rebuild when its own or an imported model or `.data` file changes; `imports = { name = path }` names the module declaring the types of each imported schema (`ImportModuleTable`), which the generated code references instead of declaring them again. |
| `typedef-ts` | Generate TypeScript declarations of typedef types as an oxc AST: classes for structs and union variants, enums with namespaces, constants, field interfaces, defaults and tag tables. A codec adds its members through `TsCodec`, as duplex-ts adds the binary codec. `TsMigrationBuilder` generates the conversions between two majors as methods `upX`/`downX` of an abstract class, abstract where a conversion is written by hand. |
| `typedef-cs` | Generate C# declarations of typedef types: classes for structs and union variants that carry only data, enums, constants, properties, defaults and `typedef-core` type metadata. Each type has a static codec class named after it (`ProgressCodec`, with a nested class per variant) that contains an enumeration's metadata and the members a codec adds through `CsCodec`, as duplex-cs adds the binary codec; so a variant or field may be named `Write` or `Read`. |
| `typedef-core` (Rust, TypeScript, C#) | What generated declarations use apart from their codec: tag tables, `Bytes`/`Fixed32`/`Fixed64` or `Optional`, the `BODY` key, pattern tables, and validation with its `Requirement` and `ValidationError` (`ValidationException` in C#). Packages with generated bindings depend on it. |

## Typecast

Typecast turns typedef values into raw form and back.

| Project | Responsibility |
|---|---|
| `typecast-core` (Rust, TypeScript, C#) | The contracts of the codecs: in Rust a `Codec` with its writer, reader and error and the `Encode<C>`, `Decode<C>`, `BorrowDecode<'de, C>` and `ValidatedDecode<C>` traits generated values implement for it; a `Envelope` (`IEnvelope` in C#) finds where a record of a byte stream ends and writes what goes before and after it; `StreamError` (`StreamException` in C#) reports a stream that doesn't separate its records correctly. |
| `typecast-stream` (Rust, TypeScript, C#) | Records of byte streams for any envelope: `RecordStream` reads records from reads of any size and retains an incomplete record until its remainder arrives, and `ChunkAssembler` joins the chunks of a record split for transmission, dropping records refused or over their limit. In Rust, `Record` is a range of a shared read buffer, `BufferPool` reuses read buffers and `OutboundRecord` reserves room for its envelope. Duplex drivers read and write batches with it, and duplex channels join fragments with it. |
| `typecast-binary` (Rust, TypeScript, C#) | Binary encoding: fields after their flags in declaration order, varints, zigzag integers, version-gated variants and members, validation while reading, and in Rust reads that borrow their input. `LengthEnvelope` separates binary records with a varuint of their length. `BinaryReader`, `BinaryWriter` and in Rust the `Binary` codec. Duplex frames and generated codecs use it; packages with generated bindings depend on it. |
| `typecast-json` (Rust, TypeScript, C#) | JSON encoding: the `Json` codec with `JsonWriter` and `JsonReader`. Fields are camelCase and absent when optional and unset, nullable values are `null`, 64-bit integers are strings, bytes are base64, members and variants are their names, a union value is an object with one entry named after its variant, and records are objects. Reads report the path, line and column of a value that fails, such as `` `lineLimits.textPerLine` at line 3, column 20 ``. `JsonStruct` writes and reads the fields of a struct into an object, for `flatten` fields; `NewlineEnvelope` separates JSON records with a newline. |
| `typecast-termbase` (Rust, C#) | Termbase encoding: typedef values as text of characters U+4000 to U+BFFF, 15 bits each, for channels that carry only printable text such as a Grey Hack print. Values follow the binary layout: varints in 14-bit groups, so values below 16,384 take one character, presence and Boolean bits 15 per character, strings as their UTF-16 length and their text. `TermbaseReader`, `TermbaseWriter` and in Rust the `Termbase` codec; Greybel's terminal extension prints its commands with it. Writers write at a minor, omitting later fields and refusing later members and variants; readers read at the data's minor and give later fields their fill or default. |
| `typecast-binary-layout` | The binary layout of a schema's types for the code generators: field blocks by the minor that introduced them, flag bits in units of a codec's flag width (`FlagWidth`: 8 for binary's bytes, 15 for termbase's characters), variant and member numbers. |
| `typecast-rs` | What the Rust codec generators share: `RustImportMinorBuilder` writes imported types at their own schema's minor. |
| `typecast-binary-layout-rs` | Generate the Rust codec of a binary-layout codec as a typedef-rs `RustCodec`: `BinaryCodec` (`Encode<C>`, `Decode<C>`, `ValidatedDecode<C>`, `BorrowDecode<C>` of the `Ref` types), from `BinaryTypeMapper`, for the reader, writer and flag units of a `BinaryLayoutCodec`. |
| `typecast-binary-rs` | Binary's `BinaryLayoutCodec` for Rust (`Binary`): `typecast_binary`'s reader and writer, flags in bytes. |
| `typecast-termbase-rs` | Termbase's `BinaryLayoutCodec` for Rust (`Termbase`): `typecast_termbase`'s reader and writer, flags in 15-bit units. |
| `typecast-json-rs` | Generate the Rust JSON codec as a typedef-rs `RustCodec`: `JsonCodec` (`Encode<Json>`, `Decode<Json>`, `ValidatedDecode<Json>`, `JsonStruct` for structs). |
| `typecast-macros` | `include_schema!("$SCHEMAS/name", major = 1, codecs = [binary, json])`, or `termbase` among the codecs: the declarations of typedef-macros with typecast-binary-rs's, typecast-termbase-rs's and typecast-json-rs's codecs; greybel-project declares `greybel.json`'s types with it. |
| `typecast-ts` | What the TypeScript codec generators share: `TsRequirementBuilder` writes the requirement arguments and pattern constants. |
| `typecast-binary-layout-ts` | Generate the TypeScript codec of a binary-layout codec as a typedef-ts `TsCodec`: the `write`/`read` members of classes (`BinaryCodec`), for the reader, writer and flag units of a `BinaryLayoutCodec`. |
| `typecast-binary-ts` | Binary's `BinaryLayoutCodec` for TypeScript (`Binary`): `BinaryReader` and `BinaryWriter`, flags in bytes. |
| `typecast-json-ts` | Generate the TypeScript JSON codec as a typedef-ts `TsCodec`: the JSON `writeJson`/`readJson` members with `jsonFields` (`JsonCodec`). |
| `typecast-cs` | What the C# codec generators share: `CsRequirementBuilder` writes the requirement arguments and `Patterns` class. |
| `typecast-binary-layout-cs` | Generate the C# codec of a binary-layout codec as a typedef-cs `CsCodec`: the `Write(writer, value)`/`Read(reader)` members of the codec classes (`BinaryCodec`), for the reader, writer and flag units of a `BinaryLayoutCodec`. |
| `typecast-binary-cs` | Binary's `BinaryLayoutCodec` for C# (`Binary`): `Typecast.Binary`'s reader and writer, flags in bytes. |
| `typecast-termbase-cs` | Generate the C# termbase codec as a typedef-cs `CsCodec` (`TermbaseCodec`): `Write(writer, value)`/`Read(reader)` members of the codec classes that take `Typecast.Termbase`'s writer and reader. |
| `typecast-termbase-greyscript` | Generate GreyScript encoders and decoders of chosen unions in the termbase codec from a layout of 15-bit flag units (`GreyScriptCodec`), with the items of one minor and decoders of lines of that minor only; greybel-library's `greybel:termbase` (the helpers, `GreyScriptCodec::RUNTIME`) and `greybel:termbase/terminal-extension` (a schema's codec, `new termbase`) are its output. |
| `typecast-json-cs` | Generate the C# JSON codec as a typedef-cs `CsCodec`: `Write(writer, value)`/`Read(reader)` members of the codec classes that take a `JsonWriter`/`JsonReader`, and an enumeration's `Json` codec (`JsonCodec`). |

## Rendering and assets

- `text-mesh/rs` implements TextMesh Pro-compatible rich text, layout, ANSI/HTML/canvas output, font data, and WebGL rendering.
- `text-mesh/shaders` contains the GLSL shader ports used by renderers.
- `text-mesh/unity` records reference behavior and fixtures from Unity.
- `assets/rs/asset-bundle` reads and writes compressed asset bundles and fingerprints.
- `assets/rs/greyhack-*-assets` embeds the game's terminal and world data.
- `assets/dotnet` provides the corresponding C# bundle support.

## Mono compatibility

`mono/rs` reproduces behavior that GreyScript inherits from Grey Hack's Mono runtime: number and string handling, seeded random numbers, dictionary ordering, and regular expressions. `mono/dotnet` records reference fixtures and provides the native Mono regex implementation.

## Shared utilities

- `common/rs/scheduler` supplies clocks, deferred tasks, and timers for Tokio, browsers, and tests.
- `common/rs/thin-str` provides compact shared immutable strings.
- `common/rs/vscode-uri` implements VS Code-compatible URI and path handling.
- [`common/ts`](../common/ts/README.md) contains shared TypeScript event, error, configuration, and WebAssembly helpers.

## Protocol and generated-code boundaries

Application protocols are declared in `protocols/<name>/model.protocol`, with their versions recorded in `protocols/<name>/.history`. Duplex's own frame layout is the schema `duplex/core` (`model.schema`), which `duplex-core` declares with typecast-macros' `include_schema!` and whose TypeScript and C# bindings typecast-binary-layout-ts and typecast-binary-layout-cs write with binary's `BinaryLayoutCodec`; `use core M.m;` in a protocol names the core version it is written for.

The definitions are the source of truth. Rust, TypeScript, and C# generators produce their types and codecs from the same versioned plans. Generated files are refreshed by their owning tests or build commands rather than edited independently.
