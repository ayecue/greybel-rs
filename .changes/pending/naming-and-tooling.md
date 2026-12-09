---
ts/emitter: major
ts/handle-error: major
ts/wasm-host: major
rs/greybel-core-macros: major
rs/greybel-symbols: major
rs/thin-str: none
rs/greybel-interpreter-macros: none
ts/greyhack-world-operations-web: none
dotnet/MonoRegex: none
rs/mono-random: none
rs/duplex-tokio: major
ts/duplex-core: major
ts/duplex-driver-stdio: major
ts/duplex-driver-http: patch
ts/duplex-driver-websocket: patch
ts/duplex-driver-worker: patch
dotnet/DuplexCore: major
rs/duplex-core: major
rs/greybel-core: major
rs/greybel-transpiler: major
rs/greybel-builder: major
ts/greybel-builder: major
duplex/builder: major
dotnet/GreyHackTestSupport: major
rs/greybel-documents-fs-provider: minor
rs/greybel-mcp: major
rs/greybel-io-terminal: none
rs/greybel-io-web: none
rs/greyhack-message-hook-client: none
rs/greybel-cli: none
rs/asset-bundle: none
rs/greyhack-text-mesh-assets: none
rs/greyhack-world-assets: none
rs/scheduler: none
rs/vscode-uri: none
rs/mono-dictionary: none
rs/mono-number: none
rs/mono-string: none
rs/text-mesh-ansi: none
rs/text-mesh-canvas: none
rs/text-mesh-font: none
rs/text-mesh-html: none
rs/text-mesh-layout: none
rs/text-mesh-setup: none
ts/greybel-vs: none
---

Methods that aren't getters start with a verb; constructors are `new` / `from_*` in Rust and `create*` in TypeScript and C#.

- emitter: `NextEmitter` is `OneShotEmitter`. handle-error: `provider` is `createReporter`, `Ctx` is `ErrorHandlerContext`. wasm-host: `wasmWorker` is `createWasmWorkerConfig`.
- greybel-core: `NodeFieldContainer::for_each_child` is `visit_children`. The one-line `if` form is named shorthand: the `shortcut` field of `If`, `IfClause` and `ElseClause` is `shorthand`, `Version::single_line_else_if` / `has_single_line_if_hints` are `shorthand_else_if` / `has_shorthand_if_hints`, and `KeywordDiagnostic::LoopInSingleLineIf` / `ElseIfInSingleLineIf` are `LoopInShorthandIf` / `ElseIfInShorthandIf`, and the node type names `IfShortcutStatement`, `IfShortcutClause`, `ElseifShortcutClause` and `ElseShortcutClause` are `IfShorthandStatement`, `IfShorthandClause`, `ElseifShorthandClause` and `ElseShorthandClause`. greybel-transpiler: `EmitState::is_shortcut` is `is_shorthand`. greybel-symbols: `Exist` is `Exclamation`, `parsed_from_texts` is `parse_texts`.
- duplex-core: `Dispatch::message` / `notification` are `dispatch_message` / `dispatch_notification`; TypeScript `Transport.of` is `Transport.resolve`, `ChannelError.message` is `ChannelError.describe`, `Driver.now` / `random` are `getTime` / `createRandomBytes`, `StreamDriver.stdio` / `child` / `tcp` are `fromStdio` / `fromChild` / `fromTcp`; C# `VersionNumber.WithLowerMinor` is `SelectLowerMinor`, `HealthCheck.With` is `ApplyOverrides`. duplex-tokio: `random_bytes` is `generate_random_bytes`.
- builder protocol 2.0: `TranspileSettings.excluded_names` and `disabled_syntax` are `name_exclusions` and `syntax_exclusions` (renames recorded in its migration).
- `greybel_builder::build`, `import` and `transform` are `BuildRun::new(message, observer).run(files)`, `ImportRun::new(message, observer).run(files)` and `Transform::run`; `greybel_mcp::serve(options)` is `Server::new(options).serve_stdio()`.

Every Rust lock file resolves each package to one version (`cargo reman dependencies check` / `update`); wasm-bindgen is 0.2.130. `cargo reman generate` regenerates bindings, assets and `dist/bin`, then builds. `cargo reman release prepare` locks the open version of each released protocol and schema, and of the schemas they import, with the `lock` command of `[languages.duplex]`. Each schema below `schemas/` is a reman project `schema/<name>` with its own changelog; a `[workspace]` `prefix` sets the ID prefix of its packages.
