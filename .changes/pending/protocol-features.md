---
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-io: minor
rs/greybel-io-web: minor
rs/greybel-documents-host-provider: minor
rs/greyhack-world-host: minor
rs/greybel-mcp: patch
rs/greybel-project: patch
rs/greyhack-terminal-web: patch
duplex/builder: minor
ts/greybel-builder: minor
rs/greybel-runtime-stdio: patch
rs/greybel-builder-stdio: patch
rs/greyhack-world-server: patch
rs/greybel-lsp-stdio: minor
---

`greybel-runtime`, `greybel-builder`, `greybel-io-web`, `greybel-documents-host-provider` and `greyhack-world-host` have the features `protocol` (the protocol's types and channels only, for the clients of the program), `program` (default: the program that serves it) and, for the runtime and the builder, `game`. The workspaces declare them with `default-features = false`, so each dependent names the features it uses. `Io` moves from `greybel-runtime` to `greybel-io`. The builder protocol 1.1's `BuildResult` has `oversized_files`, why Grey Hack can't save each file longer than its per-file limit; `GameFileLimit` is the builder's own, and `SourceMapIndex` stays in the `protocol` feature.

Each program's library has its command-line arguments and run logic, so the executables and the examples the tests start run the same code: `greybel_runtime::RuntimeProgram` (with `RuntimeServices` for a terminal renderer or the worlds of runs without `--world`), `greybel_builder::BuilderProgram`, `greyhack_world_host::WorldServerProgram` and `greybel_lsp_stdio::LanguageServerProgram`, beside the existing `greybel_daemon_server::DaemonProgram`. `greybel-runtime --world` takes the endpoint the daemon passes.
