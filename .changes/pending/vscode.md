---
ts/greybel-vs: major
rs/greybel-builder: minor
ts/greybel-builder: minor
duplex/builder: minor
rs/greyhack-setup: minor
rs/greyhack-setup-wizard: minor
dotnet/GreyHackMessageHook: patch
rs/greybel-project: minor
rs/greybel-cli: minor
ts/greybel-api-reference-site: patch
rs/greybel-runtime: patch
ts/greybel-lsp-web: patch
rs/greyhack-world-operations-web: patch
---

- **Control center:** the Greybel control center lists builds, imports, runs and debug sessions, with cancellation, profiling, world management and Grey Hack setup. Native programs also list and delete saved worlds, and builder protocol 2.0 adds `CheckGame`.
- **Run history and profiling:** expandable job details, run/debug/build again actions, per-run daemon titles, a sortable profile pane with source links, and optional CodeLens for self time and calls. Launch configurations accept `profile: true`. **Open output** selects a run's source, restoring its read-only final screen after eviction or reload.
- **Output preview:** the terminal in a window like Grey Hack's Terminal, titled after its source, with the output of the last runs. Jobs retain up to 2,000 entries after the last clear.
- **Builds:** a build or import started while one runs cancels the running one; the latest 20 per workspace are listed.
- **Native programs:** one universal VSIX without native programs replaces the nine platform packages. The extension prompts once to install the native toolchain of its version (**Greybel: Install the native programs**); until then, and where native programs can't run (VSCodroid), the WebAssembly programs run, with an unsaved world and without Grey Hack.
- Builds and debug sessions are tasks of the machine's daemon; `greybel.world.port` is replaced by `greybel.daemon.port`.
- **Create greybel.json** and `greybel init` write the entry and the default seed.
- `greybel.features` (default `["terminal-extension"]`) selects the Greybel features a simulated run enables; launch configurations accept `features`, and `greybel.json` `run.features` is the default. An empty list runs with a vanilla Grey Hack terminal, for testing a program's fallback.
- `poll_input` reads an arrow or function key correctly when the terminal hands over several keys at once, such as an arrow key's automatic repeats.
- A GreyScript launch configuration starts a debug session even when no GreyScript file has been opened yet: the extension activates on `onDebugResolve:greyscript` as well as on the language.
