---
ts/greybel-vs: major
rs/greybel-runtime: patch
rs/greybel-cli: minor
---

VS Code carries no native programs: one universal VSIX for every platform and VS Code for the Web replaces the nine platform packages. A development build uses the toolchain's programs in `dist/bin`; a published extension uses the toolchain version it is built for (greybel-cli's) from the toolchain store `greybel/toolchains` of the data folder, which it offers once to download, verifies with SHA-256 and installs; **Greybel: Install the native programs** does it later. Until then, and where it can't run, the WebAssembly programs run. Builds and debug sessions are tasks of the machine's daemon (`greybel-daemon`, which the window starts when none runs): the daemon starts `greybel-builder`, or `greybel-runtime` with the world server of the session's seed (`greyhack-world-server`), and relays their protocol channels to the window, so `greybel ps` lists them. The language server runs `greybel-lsp`, game setup `greybel setup`. A world service's key includes its worlds folder, so a request with another folder gets its own server. The setting `greybel.world.port` is replaced by `greybel.daemon.port`, the daemon's port. The release workflow packages the one VSIX and publishes it after greybel's release is on Spaces.
