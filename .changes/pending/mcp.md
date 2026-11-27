---
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-api-reference-web: patch
rs/greybel-builder: minor
rs/greybel-bundler: major
rs/text-mesh-core: minor
rs/text-mesh-raster: minor
rs/greyhack-terminal-text: minor
rs/greyhack-terminal-video: minor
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
rs/greybel-interpreter: minor
rs/greybel-runtime: minor
rs/greybel-runtime-client: minor
ts/greybel-runtime: minor
duplex/runtime: minor
rs/greybel-io-terminal: patch
---

`greybel mcp` gains:

- interactive sessions (`session_start`, `session_input`, `session_wait`, `session_end` and more) for runs, debugging and REPLs, with input, breakpoints, groups of a project's entries and Grey Hack (`in_game`);
- `run` with `programs` (one shared world), `breakpoints`, `watch`, `max_stops`, `keys`, `report` (`summary`: counts and layout notes; `styles`: also each line's styles; `ignore_overlaps`), `screenshot` (PNG drawn with Grey Hack's fonts, new `text-mesh-raster`) and `screenshot_path`, `frames` (a contact sheet or images of the terminal over the run) and `performance` (frame count, intervals and characters per frame, and in simulated runs each function's calls, self, total and waiting time from the new interpreter profiler, runtime 1.1 `Launch.profile` and `ProfileReport`); `run_tests` (cases inline or from `cases_path`), `world`, `guide_search` / `guide_read`, `quick_fixes` / `apply_fix`, `game_setup_status`, `game_setup` (`--allow-game`) and `update_check`;
- six Agent Skills, through the MCP Skills extension and `skill://` resources, installed with `greybel skill install`;
- `project` and `entry` for tools that take a program; empty optional text fields count as absent; an argument a tool doesn't declare fails; `build` warns about files longer than Grey Hack saves.
- code tools skip every folder with a `.greybel-source-maps.json`, and `find_symbol` with a folder `path` searches only that folder; `build` and `transform` take `mode` as `greybel.json` spells it (`Uglify`; lower case still works); `guide_search` lists the sections with the most of the words first.

`session_start` with `stream` and `greybel execute --stream [PORT]` stream the terminal live over HTTP on 127.0.0.1: Motion JPEG for browsers, VLC and OBS, YUV4MPEG2 for VLC and ffmpeg (new `greyhack-terminal-video`); `session_screen` with `frames` shows the frames since the previous call. `greybel execute --screenshot FILE` saves the terminal image. Simulated runs report output beyond Grey Hack's 160,000-character limit. `poll_input` receives keys in the web editor and VS Code (io 1.1 `PollKey`), as in Grey Hack's terminal. In the CLI terminal, `poll_input` returns the latest key pressed since the previous poll instead of one queued key per poll.

**Upgrade:** `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`; `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
