---
duplex/greyhack: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackTestSupport: none
rs/greyhack-behaviour: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
rs/greyhack-setup: minor
rs/greyhack-message-hook-client: minor
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-mcp: patch
rs/greybel-cli: patch
ts/greybel-runtime: minor
ts/greybel-builder: minor
ts/greybel-vs: minor
duplex/runtime: minor
duplex/builder: minor
dotnet/GreyHackMessageHookProxy: patch
rs/greybel-bundler: major
---

- Contracts are updated to Grey Hack 0.9.7398 (no message changed); the simulated world follows its permissions for recreated system logs, `/var/system.log` and `/etc/passwd`.
- Builds and imports into the game have no 120 s limit (they stop when the game exits or freezes), report progress per stage and file (greyhack 1.1 `BuildProgressRpc`), send up to 32 files ahead and run no folder-creation script; the message hook creates files five at a time and handles game messages in arrival order. 250 files take about 8 s instead of 9.5 s. VS Code shows a Cancel button.
- Greybel warns when the message hook has another version than it implements (runtime and builder 1.1 `HookVersionNotice`).
- The message hook mirrors each program terminal live and captures screenshots and per-batch frames with the player's theme (greyhack and runtime 1.1); MCP and CLI use these images by default and report simulator fallbacks.
- In-game profiling reports function calls, self, total and wait times at original source locations. Self time excludes pauses between Grey Hack's execution slices; older hooks run without a profile and report the required update.
- For terminal images, the message hook stores only the output after the last `clear_screen` of a windowless program.
- The message hook closes the terminal and code editor windows a build opens; closing them failed before.
- Normal in-game sessions can pause, evaluate variables while paused and resume without starting in debug mode.
- **Upgrade:** `Deployment` has no `pre_script`.
- Installer scripts write line breaks in file contents as `char(10)` and `char(13)` instead of literal line breaks, which Grey Hack no longer accepts inside strings ("missing closing quote"); an installer is now a single line.
- In-world builds, including expanded `import_code` sources and programs launched in the simulated world, reject line breaks inside string literals with Grey Hack's lexer message and line number. Project builds still accept the Greybel extension and transpile the breaks to `char(10)`.
