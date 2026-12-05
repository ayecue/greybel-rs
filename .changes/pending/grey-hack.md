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

- A program that fails in the game reports Grey Hack's error with its original file and line (greyhack 1.1 `ContextErrorRpc`) instead of "The program failed in Grey Hack.".
- On Apple Silicon with BepInEx 5, `greybel setup status` recommends the Steam launch option `/usr/bin/arch -arm64 /bin/sh "<game folder>/run_bepinex.sh" %command%`, so the game runs natively instead of under Rosetta (9 to 25% faster scripts). Update the launch option in Steam once.
- In-game runs send `keys` and session keys to `poll_input` as Grey Hack's terminal does for a player: the key name while a key is down, repeated every 250 ms, then `""`.
- Contracts are updated to Grey Hack 0.9.7398 (no message changed); the simulated world follows its permissions for recreated system logs, `/var/system.log` and `/etc/passwd`.
- Builds and imports into the game have no 120 s limit (they stop when the game exits or freezes) and VS Code shows a Cancel button; how they write files is described under the deploy script.
- Greybel warns when the message hook has another version than it implements (runtime 1.1 and builder 2.0 `HookVersionNotice`).
- The message hook mirrors each program terminal live and captures screenshots and per-batch frames with the player's theme (greyhack and runtime 1.1); MCP and CLI use these images by default and report simulator fallbacks.
- In-game profiling reports function calls, self, total and wait times at each function's own file and line (message-hook schema `ProfileEntry.source`), and per-line times with `profile_lines`. It reads the clock only when the call stack or line changes and excludes waits and the pauses between Grey Hack's execution slices, adding about 15% to a raycast game's frame; older hooks run without a profile and report the required update.
- For terminal images, the message hook stores only the output after the last `clear_screen` of a windowless program.
- The message hook closes the terminal and code editor windows a deploy opens; closing them failed before.
- Normal in-game sessions can pause, evaluate variables while paused and resume without starting in debug mode.
- Installer scripts write line breaks in file contents as `char(10)` and `char(13)` instead of literal line breaks, which Grey Hack no longer accepts inside strings ("missing closing quote"); an installer is now a single line.
- In-world builds, including expanded `import_code` sources and programs launched in the simulated world, reject line breaks inside string literals with Grey Hack's lexer message and line number. Project builds still accept the Greybel extension and transpile the breaks to `char(10)`.
- A `debugger` statement stops in the game on its own line, as in the simulator, instead of on the next statement; a final `debugger`, as in-game `repl` sessions append, now stops instead of letting the program end.
- A program that ends at once still gets a game screenshot: greyhack 1.1 `CreateContextRpc` takes `capture_width`, `capture_height` and `capture_frames`, so the hook draws from the first output.
- The message hook classifies every Greybel request by the game modes it works in. In multiplayer, where the game's server isn't in the player's process, it refuses requests that reach server objects (running and debugging programs, terminal captures, commands on the internal bash) with the new `RequestRefusalRpc` and a reason; builds and imports continue to work online. Without an active game only status probes receive responses. Clients turn a refusal into an error with that reason, and asset uploads treat a refused record read as "upload every asset".
- Running a program in Grey Hack while the player is in a multiplayer game fails with a clear reason (in-game runs need single-player; building and importing work online) instead of the misleading "no active single-player game".
- The message hook times how long its off-screen copy of Grey Hack's terminal takes to add each output batch of a Greybel program and sends it as `TerminalLayoutRpc`.
- The message hook decodes each received message once, and release builds no longer build log text.
- From `greybel.init` on, the message hook writes snapshots with every press of the last second, the keys still down, command failures and output truncation into the program's input; the requests `Hello`, `Size`, `TextSize` and `Commit` travel as hidden `user_input` prompts that the hook responds to within one frame, typed lines still reach a `user_input` without a request, and a size requested after a window command reports its final layout.
- The player terminal's canvas region has a 16-pixel collapse bar. Collapsing gives its space to text without changing `term.size`, `term.text_size`, mirror images or snapshots; a red dot marks frames shown while collapsed until expansion shows the latest frame.
- The message hook's `Features` config entry lists enabled Greybel features and defaults to `terminal-extension`. Without it, programs see vanilla terminal behavior and `greybel.init` returns 0. `greybel setup configure --features <LIST>` and VS Code's setup view change the list, and setup status reports it.
