---
ts/greybel-vs: major
rs/greybel-builder: minor
ts/greybel-builder: minor
duplex/builder: minor
rs/greyhack-setup: minor
rs/greyhack-setup-wizard: minor
dotnet/GreyHackMessageHook: patch
greybel-vs: patch
rs/greybel-project: minor
rs/greybel-cli: minor
ts/greybel-api-reference-site: patch
rs/greybel-runtime: patch
ts/greybel-lsp-web: patch
rs/greyhack-world-operations-web: patch
---

- **Control center:** a Greybel view in the activity bar lists running and recent builds, imports, runs and debug sessions with Cancel, shows Grey Hack's setup and the running game (checked every 5 s while visible), the simulated world with **Reset world**, and the setup page that **Greybel: Set up Grey Hack** opens. Builder protocol 1.1 adds `CheckGame`. `bepinex install --zip FILE` no longer requires `--bepinex`.
- **Output preview:** the terminal in a window like Grey Hack's Terminal, titled after its source, with the output of the last runs.
- **Builds:** a build or import started while one runs cancels the running one; the latest 20 per workspace are listed.
- **Native programs:** one universal VSIX without native programs replaces the nine platform packages. The extension asks once to install the native toolchain of its version (**Greybel: Install the native programs**); until then, and where native programs can't run (VSCodroid), the WebAssembly programs run, with an unsaved world and without Grey Hack.
- Builds and debug sessions are tasks of the machine's daemon; `greybel.world.port` is replaced by `greybel.daemon.port`.
- **Create greybel.json** and `greybel init` write the entry and the default seed.
- Settings changed right after the extension wrote `greybel.json` are no longer reverted, and writing a setting back keeps what it doesn't show, such as the entries after the first.
