---
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-api-reference-web: patch
rs/greybel-builder: minor
rs/greybel-bundler: major
rs/text-mesh-core: minor
rs/text-mesh-raster: minor
rs/greyhack-terminal-text: minor
rs/greyhack-terminal-web: major
rs/greybel-io: minor
rs/greyscript-intrinsics: patch
rs/greybel-runtime-web: none
rs/greybel-runtime-stdio: none
rs/text-mesh-webgl: none
rs/greyhack-setup: patch
duplex/io: minor
rs/greybel-io-web: minor
ts/greybel-io-web: minor
ts/greybel-runtime-web: patch
ts/greybel-editor-web: patch
ts/greybel-vs: patch
rs/greyscript-meta: patch
rs/greybel-core: patch
---

`greybel mcp` gains:

- interactive sessions (`session_start`, `session_input`, `session_wait`, `session_end` and more) for runs, debugging and REPLs, with input, breakpoints, groups of a project's entries and Grey Hack (`in_game`);
- `run` with `programs` (one shared world), `breakpoints`, `watch`, `max_stops`, `keys`, `report` (styles and layout notes) and `screenshot` (PNG drawn with Grey Hack's fonts, new `text-mesh-raster`); `run_tests`, `world`, `guide_search` / `guide_read`, `quick_fixes` / `apply_fix`, `game_setup_status`, `game_setup` (`--allow-game`) and `update_check`;
- six Agent Skills, through the MCP Skills extension and `skill://` resources, installed with `greybel skill install`;
- `project` and `entry` for tools that take a program; empty optional text fields count as absent; `build` warns about files longer than Grey Hack saves.

`greybel execute --screenshot FILE` saves the terminal image. Simulated runs report output beyond Grey Hack's 160,000-character limit. `poll_input` receives keys in the web editor and VS Code (io 1.1 `PollKey`), as in Grey Hack's terminal.

**Upgrade:** `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`; `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
