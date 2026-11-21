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
rs/greybel-cli: minor
rs/greybel-mcp: minor
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-runtime-stdio: minor
rs/greybel-builder-stdio: minor
rs/greyhack-world-host: minor
rs/greyhack-world-server: minor
rs/greybel-documents-fs-provider: minor
rs/greybel-documents-host-provider: patch
ts/greybel-documents-host-provider: patch
rs/greybel-io-terminal: minor
rs/greybel-io-web: patch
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
---

Greybel's programs run under one daemon per machine. `greybel-daemon` listens on 127.0.0.1:41741, admits only clients with the token of its token file (`greybel/daemon/<port>.token` in the data folder, or `GREYBEL_DAEMON_FOLDER`), starts programs as tasks in process groups of their own (job objects on Windows), so stopping a task ends the processes its program started, records what they report over the new task protocol (progress, state line, output, log, `Ready`), relays their own protocol channels to the connection that controls the task without decoding them, moves a task to another connection (`Attach`), ends a task with its controlling connection unless it is detached, retains the 50 most recent ended tasks, and stops after an idle time. It runs services that tasks use, such as the world server of a seed: a `Start` names them (`ServiceUse`), the daemon starts each once for all requests of its key, waits for its `Ready`, and passes its endpoint to the program. The new daemon protocol (`protocols/daemon`) carries this between clients and the daemon.

`greybel-daemon-server` is the daemon: a platform-neutral core, `Daemon`, which routes to one service per domain (connections, tasks, services, toolchains, updates) over the platform's capabilities `ConnectionPolicy` and `ProgramLauncher`, and, where the platform has them, `ToolchainProvider` and `DaemonReplacement`; `NativeDaemon` is the machine's platform and `DaemonProgram` serves it for `greybel-daemon`. `greybel-daemon-client` connects to it, starting it when none runs (`DaemonClient`, `DaemonCommand`), has it start programs for a client (`ProgramLauncher`), and reports for a supervised program (`TaskReporter`). `greybel-runtime-client` and `greybel-builder-client` are the editor side of a runtime and a builder that the daemon starts (`RuntimeClient`, `TerminalServer`, `WorldService`, `BuilderClient`, `DeployReport`); they depend on the runtime and builder protocols only. `DocumentServer` moved to `greybel-documents-fs-provider`. The documents protocol 1.1 accepts messages up to 16 MiB. `duplex-core` relays a channel by its id and roles without its protocol type (`Transport::spawn_channel`, `Transport::has_channel`). The new `greybel-data-manager` crate's `DataManager` describes Greybel's folder in the user's data folder: `daemon` (token files, or `GREYBEL_DAEMON_FOLDER`), `toolchains` and `worlds`; in TypeScript, greybel-daemon-client's `DataManager` has `daemonFolder`, `toolchainsFolder` and `worldsFolder`. `TaskReporter::has_supervisor` tells whether the daemon started the process.

Every client requests its programs from the daemon: `greybel execute`, `repl`, `build` and `import`, the MCP server, and VS Code. The daemon starts `greybel-runtime` with the world server of the run's seed (`greyhack-world-server`), or `greybel-builder`; the client is the editor, serving the program's terminal, input and files. `--own-world` (`GREYBEL_OWN_WORLD`) runs a world server for the run alone, in memory. The CLI's `--daemon-port` (`GREYBEL_DAEMON_PORT`) and `--daemon-idle-timeout` (`GREYBEL_DAEMON_IDLE_TIMEOUT`) choose the daemon, `greybel daemon stop`, `greybel ps` and `greybel stop <task>` stop it and list and end its tasks, and `greybel world locate|reset --seed` give the address of a seed's world server and generate its world again. `greybel daemon ps` lists a task whose program ended with an error instead of an exit code as `failed` (`TaskEnd::Failure`). The daemon protocol's `StopService { key }` stops a running service by its key, so the next request starts it again (`DaemonClient::stop_service`).

This replaces the shared world server of 3.0: `--world-port` is now `--daemon-port`, the daemon runs a world server per seed, so a run whose seed differs from the running server's shares its own seed's world instead of falling back to a private one, `greybel world serve` is removed (the daemon starts `greyhack-world-server`), `greybel world reset --world-port` is `greybel world reset --seed`, and the `greybel-runtime-world` crate is removed: in-process worlds for tests are in `greybel-test-support`.

A client the daemon denies reads the token file again and opens once more only when the token changed, which means a new daemon replaced the previous one; the token file is read after connecting, so a port without a daemon is reported as such.

The new `greybel-toolchain` crate reads Greybel's release feed (moved from the CLI's updater) and stores versions of the toolchain side by side in `greybel/toolchains` of the data folder, with `toolchains.json` recording their archive checksums and last use; a toolchain is the release archive's programs: `greybel`, `greybel-daemon`, `greybel-runtime`, `greybel-builder`, `greyhack-world-server` and `greybel-lsp`. The daemon is the only writer of the store: it starts a task's program from the version its `toolchain` names, installing it when no installed version fits, and prunes versions without a use for 30 days except its own and those of running tasks. A version without a record in `toolchains.json`, such as one another program installed, gets one on its first use. `greybel toolchain list|install|remove|path` manages them through the daemon (`FindToolchain` looks a version up without installing it, `ProgramPath` installs it), which refuses to remove a version that a running task's program or the daemon itself is from (`RemoveToolchain`); `greybel update` replaces every program beside `greybel` and restores the previous ones when one can't be replaced, and greybel's release archive contains all of them. The io protocol 1.1 reports Grey Hack's output limit (`OutputLimit`) and when the program starts (`ProgramStart`), so key press times count from there. VS Code asks the daemon for its version (`FindToolchain`, then `ProgramPath`), and its builds, debug sessions and world servers request the daemon's programs of that version. When no daemon runs, it starts the standalone `greybel-daemon` of its own version from `greybel/toolchains/.bootstrap/<version>`, downloaded once from the release, which publishes it per target (`daemons` in `release.json`), and checked against its SHA-256.

A daemon that refuses a client's version says which versions don't match and which side to update: *"The Greybel daemon on port 41741 (greybel 0.3.0): The provider is at version 1.0 which does not satisfy the client requirement of 2.x. Please update the provider."* The new daemon-host protocol (`protocols/daemon-host`), which never gets another major version, describes the daemon, updates it and stops it, so clients of every version reach it. `Update` replaces the daemon on the same port with the daemon of the newest release that meets a requirement, else of a version, which it installs; it stops world servers, which save their worlds, and refuses while runs, builds or debug sessions use the daemon unless `force` stops them. `Shutdown` is part of it.

`greybel daemon update [--version V] [--force]` updates the daemon, and `--daemon-auto-update` (`GREYBEL_DAEMON_AUTO_UPDATE`) updates an older daemon when a command connects to it. VS Code offers **Greybel: Update the daemon** when the daemon is older than the extension, asking before it stops running tasks, and `greybel.daemon.autoUpdate` updates it without asking when nothing uses it. `greybel-daemon` reports the version of the toolchain it ships in (greybel's), not its own crate's. `DaemonProcess` (feature `launch`) starts a daemon process for clients and for the daemon an update starts; an update whose new daemon exits right after it listens fails with its log, and an update to the daemon's own version reports when its program is unknown.

The web extension, the desktop extension where native programs can't run, and the web editor run the same daemon as the machine, in a worker: `greybel-daemon-web` serves `WebDaemon`, the daemon's platform for web workers, and greybel-daemon-client's `WebDaemon` (`greybel-daemon-client/web`) hosts it, starting, connecting and terminating the workers of its tasks on its requests. The runtime, builder and world server workers are its tasks, started by program name as on a machine (`greybel-runtime`, `greybel-builder`, `greyhack-world-server`); a world server is a service of the daemon that reports `Ready` and accepts the connection the daemon passes each runtime, and resetting the world generates it again through the world-host protocol. A worker gets its parameters, such as `seed` and its `task`, from the `{ greybelParameters }` message its host posts before the worker's ports, also with no parameters (`WorkerParameterTable`). The daemon removes a stopped service, so the next request starts it again.

`greybel` no longer depends on greyscript-intrinsics, so it contains no interpreter, and release builds build it apart from the daemon's programs so it gets only the protocol features of their crates. A test checks with `cargo tree` that it contains no interpreter, intrinsics, world or database and uses the daemon, runtime, builder and world-host crates with their `protocol` feature only.
