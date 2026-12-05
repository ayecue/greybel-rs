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

`greybel mcp` grows from building, checking and single runs into a toolkit for developing programs in the simulator and in Grey Hack:

- **Runs:** `run` takes `programs` (2 to 8 programs in one world), `breakpoints` (with `condition` and `hit_condition`), `watch`, `max_stops`, `locals` and `keys`. The runtime resolves breakpoints against the program it compiled, including function bodies, imported files and lines inside a multi-line statement, and reports moved, rejected and unreached breakpoints; stack frames use function names. `timeout_seconds` counts from the program's start, after the world and assets are ready. Results name the world seed and whether the world is shared or private.
- **Sessions:** `session_start`, `session_input`, `session_wait`, `session_screen`, `session_pause`, `session_continue`, `session_step` and `session_end` run, debug and REPL programs interactively, alone, as a group of a project's entries or in Grey Hack. `session_pause` and `session_continue` also pause normal runs (runtime 1.1 `Launch.pausable`), without compiling debug statements. `session_start` with `stream`, and `greybel execute --stream [PORT]`, stream the terminal over HTTP on 127.0.0.1 as Motion JPEG and YUV4MPEG2 (new `greyhack-terminal-video`).
- **Keys:** after `greybel.init`, key-downs of different keys overlap (`w` down for 2 s while `LeftArrow` is down from 0.5 s to 1 s), as `greybel.active_keys` reports in simulated runs. Each key takes `at_seconds`, `duration_seconds`, `repeat_seconds` with `until_seconds`, or `at_poll` with `polls` (numbered keyboard-reading `poll_input` calls, simulated runs only); `keys_from` counts times from the start, the first output or the first output showing a text. Results list when the program read each key. `session_input` accepts the space key as `" "` or `Space`.
- **Terminal text:** `run`, sessions and `run_tests` take `terminal: "auto"` (default), `"full"`, `"text"` or `"none"`; `auto` shows only readable lines when more than 8 have no letters or digits after removing rich-text tags and cut fragments, or consist mostly of tag text, and both `auto` and `text` omit the remnants of terminal-extension command lines Grey Hack cut. `text_path` saves the printed lines with their tags.
- **Features:** `run`, `session_start` and `run_tests` take `features` (default all) selecting the Greybel features a simulated run enables (runtime 1.1 `Launch.features`, the `Feature` enum). Without `terminal-extension` the terminal is vanilla Grey Hack: `greybel.init` shows its "Press any key to continue" prompt and returns 0, command lines print as text and nothing executes them, for testing a program's fallback. A `run_tests` case's own `features` overrides the call's, so one suite covers both. `greybel execute --features terminal-extension` (or an empty `--features`) sets the same list; `greybel.json` `run.features` is the default.
- **Reports:** `report` (`"summary"` or `true`, `"styles"`, `"geometry"`, `"lines"`) describes the terminal's layout: rows from `<br>` and from wrapping, glyphs past the window or over other glyphs and lines, gaps below short printed lines with the rows that fill the 24 px minimum, line heights and vertical offsets measured with the layout engine, and each line's visible and tag characters against the 256 and 2,048 Grey Hack allows before splitting a line. Equal diagnostics are joined across lines. `ignore_overlaps` (`true` or line ranges) and `ignore_overlap_glyphs` omit intentional overlaps. An in-game report uses the size of Grey Hack's terminal.
- **Images:** `screenshot` and `screenshot_path` draw the terminal with Grey Hack's fonts (new `text-mesh-raster`); `region`, `scale` (0.1 to 16), `window_width` and `window_height` shape it, and `images: "saved"` only saves images. `compare_image` with `compare: "side"`, `"difference"` or `"colors"`, `compare_region` and `compare_path` compare the screenshot with a reference picture. `frames` selects frames by `count`, `every_seconds`, `at_seconds`, `from_seconds` and `to_seconds`, saves them to `folder` or a contact sheet at `sheet_path`, lists changed pixels with `changes` and marks frames showing nothing as `(empty)`. In-game screenshots, frames and streams use images drawn by Grey Hack, attached to their frames by print count (greyhack 1.1 `TerminalFrameRpc.print_count`, runtime 1.1 `GameFrame`); with an older hook or without a graphics device the simulator draws them, and the result says why.
- **Performance:** `performance` reports frames, their intervals and characters against Grey Hack's 160,000 per update, the widest and most tagged printed lines, and functions by self time (`function_limit`; `per_frame` for the time after the first frame, with each function's time per frame and share of the frame's work). `line_profile` adds source lines by self time, in simulated and in-game runs. Simulated runs report interpreter work per frame without waits (io 1.1 `OutputBatch.work_microseconds`) with an estimate for Grey Hack per workload; in-game runs count terminal updates and report the work Grey Hack measured per update, text layout time, terminal-extension command decoding and execution time with command characters per update, and scene `show` commands in total and by median and max per update (greyhack 1.1 `ContextWorkRpc`, `TerminalLayoutRpc`; runtime 1.1 `GameLayout`). `frame_work` lists each frame's work, `repeat` (2 to 10) gives the median and range across runs, and a warning names replacement frames printed in several prints, which Grey Hack can show half drawn. The interpreter's `InterpreterOptions.profile` is a `ProfileFlags` bit set (`FUNCTIONS`, `LINES`), runtime 1.1's `Launch.profile` takes the same bits and returns `ProfileReport`, and TypeScript `LaunchOptions.profileFlags` passes them.
- **Benchmarks:** the `benchmark` tool times a snippet: `setup` once, then `body` in a loop and an empty loop, reporting the time per iteration and the Grey Hack estimate, or the measured time with `in_game`. In-game `run`, `benchmark` and `run_tests` calls take turns, and a call that waited says so.
- **Tests:** `run_tests` runs cases inline or from `cases_path`, in the simulator or one after another in Grey Hack. Each case can set `path` (relative to the cases file), `params`, `input`, `keys`, `keys_from`, `timeout_seconds` and `terminal`, check `expected_output`, `contains`, `excludes`, `numbers` (a number after a text within a range) and `expected_exit`, and save and compare a screenshot (`screenshot_path`, `compare_image`, `compare_path`). Failing cases show the end of their terminal; `terminal_on_pass` shows it for passing cases too.
- **Building:** `build` takes `split` to override `build.split`, lists every output file's characters against 160,000, names the in-game folder `import_code` uses, sums up assets and installer scripts (all of them with `list_files`), and writes builds over 20,000 characters to a temporary folder. `build` and `transform` take `mode` as `greybel.json` spells it.
- **Checking and code tools:** `check` analyses a file within the programs that import it, resolves absolute imports from the project folder, analyses with the project's `#envar` and `#if` build values and lists them, and lists hints only with `hints: true`. `find_symbol`, `document_symbols`, `find_references`, `describe`, `call_hierarchy` and `rename` follow includes and imports, skip build folders with source maps and cover Greybel's public library modules (`path: "greybel:scene"`; the internal `greybel:termbase` codec modules are refused with the public ones listed). `api_reference` suggests close names and resolves bare globals; `api_search` ranks exact names first and lists library functions by their import name, such as `scene.Image.blit (greybel:scene)`; `guide_search` and `guide_read` search and read the guide, by `chapter > section` or section alone.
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
- Runs, `in_game` runs and test cases of a project import the `build.pack` modules their entries generate from the current PNG files (`PackOverlay` now owns its provider), so a module older than its PNG files no longer fails with `Key Not Found`; the result notes a project module that differs, which `pack` or `build` rewrites (`PackModule::is_current`). A `code` run without `project` and without `assets: true` no longer plans an upload of the `build.pack` files, so it never deletes the project's assets in the world.
- A failed `run` with a screenshot or `compare_image` says that its images show the terminal when the program failed (`TerminalInspection::describe_failure_images`).
- `run` with `breakpoints` reports how often each breakpoint's statement was reached and how often its condition was true, so a condition that was never true reads `Breakpoint src/input.src:46 was reached 53 times; its condition polled.len > 0 was never true.` instead of `never reached`. The runtime counts the reaches and sends them in the new runtime protocol 1.1 message `BreakpointReport` before the launch response of a debug run (`Host::report_breakpoints`, `RuntimeReport::report_breakpoints`).
- `performance` notes a program that draws more than two scene frames or replacing prints per terminal update, in simulated runs and in-game, with the frames it drew against the updates the run measured, since the terminal shows only the last frame of each update (`FrameLog::describe_unseen_frames`, `Frame::show_count` and `Frame::replace_count`); the half-drawn frame warning no longer applies to batches of several replacing prints.
- With `--allow-game` and a responding single-player game, simulated `run` with `performance` and `benchmark` give their Grey Hack estimate as one line with the range and a pointer to `in_game: true`, instead of one line per workload. A program that shows a `greybel:scene` scene is estimated with the slowdown measured on scene programs alone (12–26×: sprites, turning meshes and Doom 33's level), instead of the 13–129× of every workload.
- In-game `performance` results, the `run` tool description and the running skill state how much profiling slows a run in Grey Hack: about 30–40% with `performance` and 45–50% with `line_profile` too, measured on a Doom-style game drawn into images (115 ms frames unprofiled, 150 ms and 166 ms profiled) and a column drawing loop (40, 57 and 60 ms).

**Upgrade:** `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`; `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
- The `pack` tool packs a project's `build.pack` images into upload files and rewrites their modules, with `level` overriding every entry's, and reports each entry's images, files and characters; `build` does the same before transpiling and lists the module it rewrote. `run` with `commands: true` lists terminal-extension transactions with their results.
- `run` accepts `code` with `project`: the snippet is a virtual `code.src` in an entry's folder and uses the project's imports, settings, assets and packs. `keys_from: "first_output"` ignores terminal-extension command lines and starts at a prompt the program waits at, and the request line of a vanilla `greybel.init` prompt doesn't appear in MCP terminal text. `terminal: "auto"` also reduces lines made mostly of rich-text tags or cut tag fragments. Asset uploads read every unchanged file back and rewrite the ones whose content differs from the asset record, naming them.
