# Architecture

Greybel is organized into independent Rust, TypeScript, and .NET workspaces. Each workspace declares its own build and test commands. Local path dependencies connect workspaces; [typeport](https://github.com/ayecue/typeport)'s duplex, typedef and typecast libraries come from crates.io, npm and NuGet.

## Dependency boundaries

Dependencies point from applications toward libraries:

- `apps/` uses the other projects; no library depends on `apps/`.
- `greybel/` uses `text-mesh/`, `assets/`, `mono/`, `common/` and typeport's packages.
- `assets/` uses `text-mesh/`.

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

## Protocols and schemas

[typeport](https://github.com/ayecue/typeport) supplies the protocol and schema languages, their version histories, the duplex runtimes and drivers (Rust, TypeScript and C#), the typedef and typecast codecs, and the `typeport` command that records versions and generates code. Greybel uses its published crates, `@typeport/*` packages and `Typeport.*` NuGet packages; the message hook compiles the `Typeport.*.Sources` packages into its one assembly, because Unity loads one assembly per plugin. typeport's [protocol definitions](https://github.com/ayecue/typeport/blob/main/docs/protocols.md) and [duplex specification](https://github.com/ayecue/typeport/blob/main/libs/duplex/SPEC.md) define the languages and the runtime behaviour.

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

- `common/rs/thin-str` provides compact shared immutable strings.
- `common/rs/vscode-uri` implements VS Code-compatible URI and path handling.
- [`common/ts`](../common/ts/README.md) contains shared TypeScript event, error, configuration, and WebAssembly helpers.

## Protocol and generated-code boundaries

Application protocols are declared in `protocols/<name>/model.protocol` and schemas in `schemas/<name>/model.schema`, with their versions recorded in their `.history` folders; `use core M.m;` in a protocol names the version of typeport's duplex core it is written for. The data types that several roles or crates share live in schemas, which protocols import.

The definitions are the source of truth. `typeport generate` writes the checked-in Rust, TypeScript, C# and GreyScript files that the root `typeport.toml` lists; a few files it can't describe are written by their owning tests. Generated files are never edited by hand.
