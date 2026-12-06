---
rs/greybel-daemon-server: minor
rs/greybel-daemon-client: minor
rs/greybel-daemon: minor
rs/greybel-runtime-client: minor
rs/greybel-builder-client: minor
rs/greybel-toolchain: minor
duplex/daemon: patch
duplex/task: patch
duplex/documents: minor
ts/greybel-daemon-client: minor
rs/duplex-core: minor
rs/greybel-cli: major
rs/greybel-mcp: minor
rs/greybel-runtime: major
rs/greybel-builder: minor
rs/greybel-runtime-stdio: minor
rs/greybel-builder-stdio: minor
rs/greyhack-world-host: major
rs/greyhack-world-server: minor
rs/greybel-documents-fs-provider: minor
rs/greybel-documents-host-provider: minor
ts/greybel-documents-host-provider: patch
rs/greybel-io-terminal: minor
rs/greybel-io-web: minor
duplex/io: patch
ts/greybel-io-web: patch
ts/greybel-vs: minor
ts/greybel-runtime-client: minor
ts/greybel-editor-web: minor
duplex/daemon-host: patch
rs/greybel-data-manager: minor
rs/greybel-daemon-web: minor
ts/greybel-daemon-web: minor
rs/greybel-runtime-web: minor
rs/greybel-builder-web: minor
rs/greyhack-world-operations-web: minor
ts/duplex-core: minor
rs/duplex-driver-stdio: none
rs/greybel-io: minor
rs/greybel-project: patch
rs/greyhack-terminal-web: patch
duplex/builder: minor
ts/greybel-builder: minor
rs/greybel-lsp-stdio: minor
rs/greybel-api-reference: none
rs/greybel-api-reference-web: none
rs/greybel-lsp-web: none
rs/greyhack-world-creation: none
rs/greyhack-world-economy: none
rs/greyhack-world-effects: none
rs/greyhack-world-guilds: none
rs/greyhack-world-intrusion: none
rs/greyhack-world-libraries: none
rs/greyhack-world-modules: none
rs/greyhack-world-npcs: none
rs/greyhack-world-operations: none
rs/greyhack-world-player: none
rs/greyhack-world-programs: none
rs/greyhack-world-router: none
rs/greyhack-world-services: none
rs/greyhack-world-shell: none
rs/greyhack-world-smart-devices: none
rs/greyhack-world-traces: none
rs/meta-utils: none
rs/miniscript-meta: none
---

- **Daemon:** `greybel-daemon` (one per machine, 127.0.0.1:41741, token file in the data folder) runs `greybel-runtime`, `greybel-builder` and one `greyhack-world-server` per seed as tasks, relays their protocol channels to the client, and stops after an idle time. New protocols: `daemon`, `task` and `daemon-host`, which never gets another major version, so clients of any version reach daemons of any version.
- **Crates:** `greybel-daemon-server`, `greybel-daemon-client`, `greybel-runtime-client`, `greybel-builder-client`, `greybel-toolchain` and `greybel-data-manager`. `greybel-daemon-web` runs the same daemon in a web worker (VS Code for the Web, the WebAssembly fallback, the web editor).
- **CLI:** commands request their programs from the daemon. New: `greybel daemon stop|update`, `greybel ps`, `greybel stop <task>`, `greybel toolchain list|install|remove|path`, `greybel world list|delete` (`delete --stop` stops a running world first), `--daemon-port`, `--daemon-idle-timeout`, `--daemon-auto-update`, `--own-world`. `greybel update` replaces `greybel` and its companion programs.
- **Toolchains:** versions are stored side by side in `greybel/toolchains` of the data folder; the daemon installs, locks and prunes them.
- **Versions:** a refused client learns both versions and which side to update (`ConnectionFailure::version_refusal()`).
- **Saved worlds:** `greyhack-world-server worlds list [--json]` and `worlds delete --seed` run as daemon tasks. The store lists file size, timestamps and format readability, and deletes through the seed and index locks, refusing a busy world. `schemas/world-list` generates the JSON types for Rust and TypeScript.
- **Protocol crates:** runtime, builder, io-web, documents-host-provider and world-host expose the features `protocol`, `program` (default) and `game`. Documents 1.1 accepts messages up to 16 MiB; io 1.1 adds `OutputLimit` and `ProgramStart`.
- **Upgrade:** `--world-port` is `--daemon-port`; `greybel world serve` is removed; `greybel world reset --world-port` is `greybel world reset --seed`; `greybel-runtime-world` is removed (test worlds are in `greybel-test-support`).
- When something other than a Greybel daemon of the user holds the daemon port, CLI, MCP and VS Code say the port is used by another program and name `--daemon-port`, `GREYBEL_DAEMON_PORT` and `greybel.daemon.port`, instead of a missing token file; the daemon writes its token file before it listens.
