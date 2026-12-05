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
- greybel-core: `NodeFieldContainer::for_each_child` is `visit_children`. greybel-symbols: `Exist` is `Exclamation`, `parsed_from_texts` is `parse_texts`.
- duplex-core: `Dispatch::message` / `notification` are `dispatch_message` / `dispatch_notification`; TypeScript `Transport.of` is `Transport.resolve`, `ChannelError.message` is `ChannelError.describe`, `Driver.now` / `random` are `getTime` / `createRandomBytes`, `StreamDriver.stdio` / `child` / `tcp` are `fromStdio` / `fromChild` / `fromTcp`; C# `VersionNumber.WithLowerMinor` is `SelectLowerMinor`, `HealthCheck.With` is `ApplyOverrides`. duplex-tokio: `random_bytes` is `generate_random_bytes`.
- builder protocol 2.0: `TranspileSettings.excluded_names` and `disabled_syntax` are `name_exclusions` and `syntax_exclusions` (renames recorded in its migration), `BuildResult.oversized_files` is `size_violations`; the 1.1 additions are part of 2.0.
- greyhack-test-support protocol (internal; its history restarts at 1.0 with the current model, no migration): replies are nouns (`Reply.Application`, `InputRequest`, `FileWrite`, `NetworkCreation`, `KernelReplacement`, `ExploitPurchase`, `LibraryReport`, `LibraryRelease`, `GameEnd`, `CtfRating`, `ZeroDayUnlock`, with their `…Reply` structs; `NetworkSaveSnapshot`, `ZeroDayCredentialRequestSnapshot`), yes/no fields start with `is_` (`is_connected`, `is_failed`, `is_first_failed`, `is_hidden`, `is_patched`, `is_closed`, `is_disabled`, `is_rebooting` and the like), and `requested_at`, `mined_coins`, `mining_cycle`, `saved_networks`, `requested_credentials`, `required_power`, `required_temperature`, `admin_restore_disabled`, `forced_login_seconds`, `broken_until` and `failed_unit_testing` are `request_time`, `coin_yield`, `mine_cycle`, `network_saves`, `credential_requests`, `power_requirement`, `temperature_requirement`, `admin_restore_exclusions`, `force_login_seconds`, `repair_date` and `is_unit_test_failed`.
- `greybel_builder::build`, `import` and `transform` are `BuildRun::new(message, observer).run(files)`, `ImportRun::new(message, observer).run(files)` and `Transform::run`; `greybel_mcp::serve(options)` is `Server::new(options).serve_stdio()`.

Every Rust lock file resolves each package to one version (`cargo reman dependencies check` / `update`); wasm-bindgen is 0.2.130. `cargo reman generate` regenerates bindings, assets and `dist/bin`, then builds.
