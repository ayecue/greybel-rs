---
rs/greybel-editor-service: minor
ts/greybel-editor-service-client: minor
ts/greybel-editor-web: patch
ts/greybel-vs: minor
rs/greybel-toolchain: minor
rs/greybel-cli: patch
rs/greyhack-setup: major
rs/greybel-mcp: patch
rs/greyhack-setup-wizard: patch
dotnet/GreyHackTestSupport: minor
rs/greyhack-message-hook-client: major
rs/greybel-source-map: major
rs/greybel-builder: minor
rs/greybel-runtime: patch
rs/typedef-schema: minor
rs/typedef-rs: patch
ts/greybel-builder: minor
dotnet/GreyHackMessageHook: patch
rs/greyhack-world-missions: none
ts/greybel-builder-web: patch
rs/greyhack-world-host: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
duplex/greyhack: minor
duplex/daemon: patch
duplex/world: minor
rs/greybel-daemon-server: patch
rs/greybel-runtime-client: patch
rs/greybel-lsp: patch
ts/greybel-daemon-client: minor
ts/greybel-project: minor
---

JSON formats shared between programs are typedef schemas with generated Rust, TypeScript and C# code: `setup --json` (`schemas/greyhack-setup`), the editor service (`schemas/editor-service`, new TypeScript package `greybel-editor-service-client`), the release feed (`schemas/greybel-release`), message-hook payloads and stored source maps (`schemas/message-hook`, `schemas/source-map`), `.greybel-source-maps.json` (`schemas/greybel-build`), `worlds.json`, `worlds list --json` (`schemas/world-list`, Rust and TypeScript), `toolchains.json` and `update-check.json`, and greybel-vs's settings (`schemas/greybel-vs`). Other formats are unchanged.

- Builds write `.greybel-source-maps.json` into the output folder (CLI, MCP, VS Code); the MCP `source_position` tool maps a built line back to its source.
- Default ports and idle timeouts are protocol constants: `DEFAULT_PORT` of greyhack 1.1 (7777) and of daemon (41741), `DEFAULT_IDLE_TIMEOUT_SECONDS` of daemon and world 1.1. greyhack-message-hook-client's `Client` is in the default feature `client`.
- The editor service responds to an invalid body with `400` and the path, line and column of the first wrong value (was `422`); its Docker image builds from the repository root.
- **Upgrade (`setup --json`):** each line is an object named after its event (`{"progress":{"message":"text"}}`) instead of a `type` field; `readiness` is an object named after its state (`{"Ready":{"port":7777}}`) instead of `kind`; BepInEx majors are `"Stable"` and `"Beta"`.
- **Upgrade (Rust):** greyhack-message-hook-client's `ContextBreakpoint` is `Breakpoint`, variables are a `BTreeMap<String, String>`, and payloads use typecast-json instead of serde. greybel-source-map's `serde` feature is removed (use `LineMap`, feature `json`). greyhack-setup's `GameStatus::report` is `create_report`.
