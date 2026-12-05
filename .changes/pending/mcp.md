---
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-api-reference-web: patch
rs/greybel-builder: minor
rs/greybel-bundler: major
rs/text-mesh-core: minor
rs/text-mesh-layout: minor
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
rs/greybel-daemon-client: patch
rs/greybel-daemon-server: patch
rs/duplex-core: patch
ts/duplex-core: patch
rs/greybel-type-analyzer: minor
ts/greybel-runtime: minor
duplex/runtime: minor
rs/greybel-io-terminal: patch
---

`greybel mcp` adds tools for building, checking, running, debugging and testing programs in the simulator and in Grey Hack:

- **Runs:** `run` supports multiple programs, conditional breakpoints, watches and scheduled keys. It reports breakpoint resolution, function-named stack frames, the world's identity and times from the program's start.
- **Sessions:** `session_start`, `session_input`, `session_wait`, `session_screen`, `session_pause`, `session_continue`, `session_step` and `session_end` run, debug and REPL programs interactively, alone, as a group of a project's entries or in Grey Hack. `session_pause` and `session_continue` also pause normal runs (runtime 1.1 `Launch.pausable`), without compiling debug statements. `session_start` with `stream`, and `greybel execute --stream [PORT]`, stream the terminal over HTTP on 127.0.0.1 as Motion JPEG and YUV4MPEG2 (new `greyhack-terminal-video`).
- **Keys:** `keys` schedules overlapping key presses at times or at `poll_input` calls, and results report when the program read each key. Simulated runs report the keys down through `greybel.active_keys`.
- **Terminal text:** `run`, sessions and `run_tests` take `terminal: "auto"` (default), `"full"`, `"text"` or `"none"`; `auto` shows only readable lines when more than 8 have no letters or digits after removing rich-text tags and cut fragments, or consist mostly of tag text, and both `auto` and `text` omit the remnants of terminal-extension command lines Grey Hack cut. `text_path` saves the printed lines with their tags.
- **Features:** `run`, `session_start` and `run_tests` take `features` (default all) selecting the Greybel features a simulated run enables (runtime 1.1 `Launch.features`, the `Feature` enum); `greybel.json` `run.features` is the default. Without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback. A `run_tests` case's own `features` overrides the call's, so one suite covers both. `greybel execute --features terminal-extension` (or an empty `--features`) sets the same list.
- **Reports:** `report` (`"summary"`, `"styles"`, `"geometry"`, `"lines"`) describes the terminal's layout: rows, glyphs past the window or over other lines, gaps below short lines, line heights and offsets, and each line's visible and tag characters against Grey Hack's 256 and 2,048 limits. `ignore_overlaps` and `ignore_overlap_glyphs` omit intentional overlaps.
- **Images:** `screenshot` and `screenshot_path` draw the terminal with Grey Hack's fonts; `region`, `scale`, `window_width` and `window_height` shape it. `compare_image` compares the screenshot with a reference picture, and `frames` selects and saves frames or a contact sheet. In-game screenshots, frames and streams use images drawn by Grey Hack (greyhack 2.0 `TerminalFrameRpc.print_count`, runtime 1.1 `GameFrame`); with an older hook or without a graphics device the simulator draws them, and the result says why.
- **Performance:** `performance` reports frames, their intervals and characters against Grey Hack's 160,000 per update, the widest and most tagged printed lines, and functions by self time (`function_limit`; `per_frame` for the time after the first frame). `line_profile` adds source lines by self time, in simulated and in-game runs. Simulated runs report interpreter work per frame without waits (io 1.1 `OutputBatch.work_microseconds`) with an estimate for Grey Hack per workload; in-game runs report the work Grey Hack measured per update, text layout time and scene `show` commands (greyhack 2.0 `ContextWorkRpc`, `TerminalLayoutRpc`; runtime 1.1 `GameLayout`). `frame_work` lists each frame's work, `repeat` (2 to 10) gives the median and range across runs, and a warning names replacement frames that Grey Hack can show half drawn. The interpreter's `InterpreterOptions.profile` is a `ProfileFlags` bit set (`FUNCTIONS`, `LINES`) and runtime 1.1's `Launch.profile` takes the same bits.
- **Benchmarks:** the `benchmark` tool times a snippet: `setup` once, then `body` in a loop and an empty loop, reporting the time per iteration and the Grey Hack estimate, or the measured time with `in_game`. In-game `run`, `benchmark` and `run_tests` calls take turns, and a call that waited says so.
- **Tests:** `run_tests` runs cases inline or from `cases_path`, in the simulator or one after another in Grey Hack. Each case can set `path` (relative to the cases file), `params`, `input`, `keys`, `keys_from`, `timeout_seconds` and `terminal`, check `expected_output`, `contains`, `excludes`, `numbers` (a number after a text within a range) and `expected_exit`, and save and compare a screenshot (`screenshot_path`, `compare_image`, `compare_path`). Failing cases show the end of their terminal; `terminal_on_pass` shows it for passing cases too.
- **Building:** `build` takes `split` to override `build.split`, lists every output file's characters against 160,000, names the in-game folder `import_code` uses, sums up assets and installer scripts (all of them with `list_files`), and writes builds over 20,000 characters to a temporary folder. `build` and `transform` take `mode` as `greybel.json` spells it.
- **Checking and code tools:** code tools follow project imports and build values and cover Greybel's library modules. `api_reference` suggests close names, and `api_search` and `guide_search` rank their results.
- **World and setup:** `world` inspects networks and computers, lists files below a `path`, and lists or deletes saved worlds (`action: "list" | "delete"`; a running world only with `stop: true`). `game_setup_status` reports Grey Hack's setup, the port in-game runs use and whether the hook responds there, and the running game's terminal sizes; `game_setup` changes the setup (`--allow-game`); `update_check` checks for updates.
- **Tool conventions:** without `code`, `path` or `project`, tools use the project of the `greybel.json` in the current folder; `project` and `entry` select a project's program; empty optional text counts as absent; arguments a tool doesn't declare fail; schemas list enum values inline; a missing file is named by its full path. When the message hook stops responding, results say when it last responded.
- **Skills and CLI:** six Agent Skills come through the MCP Skills extension and `skill://` resources and install with `greybel skill install`. `greybel mcp call TOOL [JSON|@FILE]` calls a tool without an MCP client, and `greybel execute --screenshot FILE` saves the terminal image.
- **Guide:** the guide documents rich-text tags as Grey Hack draws them (`<scale>`, `<indent>`, `<pos>`, `<voffset>`, `<mark>` height and extent, `<line-height>` overlays), the terminal's line spacing and 24 px minimum line height, terminal sizes, key repetition for `poll_input` and any-key `user_input`, how replacing prints share an update, fractional indexes, `range` counting down, and loop costs measured in Grey Hack.

Elsewhere:

- `poll_input` receives keys in the web editor and VS Code (io 1.1 `PollKey`); in the CLI terminal it returns the latest key pressed since the previous poll.
- Simulated runs report output beyond Grey Hack's 160,000 characters per update.
- The `list.pop` and `list.pull` descriptions say "If the `list` is empty".
- A single-line `if` followed by `else if` (`if a then b else if c then d`), which Grey Hack rejects, reports `a single-line 'if' can't continue with 'else if'` with a hint to write a block.
- The type analyzer warns when a map with dynamic keys calls an unknown method.
- Auto-compile resource folders have stable names derived from the project across repeated builds.
- Rust, TypeScript and C# transport batching preserve fragment offsets when a batch also contains complete frames, which broke large relayed messages. Runtime connection failures include the process exit, the runtime log or the end of the daemon log.
- A failed `run` with a screenshot or `compare_image` says that its images show the terminal when the program failed (`TerminalInspection::describe_failure_images`).
- Breakpoint results separate statements that were never reached from conditions that were never true, with reach and condition counts. The runtime sends these counts in the runtime protocol 1.1 message `BreakpointReport`.
- `performance` notes a program that draws more than two scene frames or replacing prints per terminal update, in simulated runs and in-game, with the frames it drew against the updates the run measured, since the terminal shows only the last frame of each update.
- With `--allow-game` and a responding single-player game, simulated `run` with `performance` and `benchmark` give their Grey Hack estimate as one line with the range and a pointer to `in_game: true`. A program that shows a `greybel:scene` scene is estimated with the slowdown measured on scene programs alone (12–26×: sprites, turning meshes and levels), instead of the 13–129× of every workload.
- In-game `performance` results, the `run` tool description and the running skill state how much profiling slows a run in Grey Hack: about 30–40% with `performance` and 45–50% with `line_profile` too.
- `run_tests` takes `window_width` and `window_height` per call or per case, as `run` does.
- In-game `run` and `run_tests` lay out the game's terminal at `window_width` × `window_height` (default 1000 × 600), so the program's `term.size`, `report` and screenshots agree.
- A differing `build.pack` module is noted once per module in a server session, across runs, sessions, program groups and test cases, until the module its files generate changes.
- A simulated run whose rich-text frames print at least 2,000 characters at median is estimated with the slowdown measured on rich-text frame programs (16–37×) and names the class it applied.

- **Upgrade:** `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`; `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
- The `pack` tool packs a project's `build.pack` images into upload files and rewrites their modules, with `level` overriding every entry's, and reports each entry's images, files and characters; `build` does the same before transpiling and lists the module it rewrote. `run` with `commands: true` lists terminal-extension transactions with their results.
- `run` accepts `code` with `project`: the snippet is a virtual `code.src` in an entry's folder and uses the project's imports, settings, assets and packs. `keys_from: "first_output"` ignores terminal-extension command lines and starts at a prompt the program waits at, and the request line of a vanilla `greybel.init` prompt doesn't appear in MCP terminal text.
