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

`greybel mcp` gains:

- Terminal reports join equal diagnostics across all lines (`Lines 1, 3 to 4, 6: ...`), cap the summary's list and the geometry listing, and note glyphs drawn over another terminal line, whose stacking Grey Hack doesn't keep stable.
- `run` with `performance` and `line_profile` adds a table of source lines by self time with hits, share and source text (simulated runs only). The interpreter's `InterpreterOptions.profile` is a `ProfileFlags` bit set (`FUNCTIONS`, `LINES`), runtime 1.1's `Launch.profile` takes the `PROFILE_FUNCTIONS` and `PROFILE_LINES` bits with `ProfileReport.lines` for the result, and TypeScript `LaunchOptions.profileFlags` passes them.
- `run` with `performance` takes `frame_work: true` for each frame's work as a bar chart and values, and `repeat` (2 to 10) for each work-per-frame figure as the median across runs with its range.
- `compare: "colors"` compares mean colors per tile of a 4×4 grid and the overlap of the color distributions, for palette tuning.
- The guide documents `<indent>`, that `<pos>` ignores it, and `<line-height=0>` overlays, checked against Grey Hack with new parity layouts.
- `at_poll` keys are refused for in-game runs; `frames` with `images: "saved"` needs `folder` or `sheet_path`; `compare_image` states the picture's size.
- The Grey Hack slowdown estimates are measured with the game running natively and without the message hook's former per-step overhead: string building 31–51×, list/map access 42–46×, raycast frame 40–45×, numeric loop 110–129×, recursive calls 43–59×. The guide adds the Rosetta cost (10–25%) and that reading globals gets slower with call depth. `per_frame` counts only calls and times after the first frame, `keys_from: "first_output"` times keys from a program's first frame, and `report: "lines"` lists each printed line in one row.
- `keys` take `at_poll` and `polls` to deliver a key on numbered keyboard-reading `poll_input` calls instead of at a time.
- `ignore_overlaps` also takes line ranges such as `[{"first": 23}, {"first": 40, "last": 46}]`, so an intentional overlap does not hide others.
- `ignore_overlap_glyphs: ["█"]` leaves out overlaps with the given characters, such as text drawn over block cells on purpose.
- `keys_from: {"output": "Ready"}` times keys from the first output after which the terminal shows that text.
- In-game frame times and output come from every print. Grey Hack's images attach to the frame they show by the print count the hook sends with each image (greyhack 1.1 `TerminalFrameRpc.print_count`, runtime 1.1 `GameFrame.print_count`), and the result says how many frames have one instead of reporting only the frames that got an image.
- `at_seconds` names times in frames dropped from the 2,000-frame log instead of calling them earlier than the first frame.
- The simulated Grey Hack estimate says the ratio depends on the workload and is left out with `line_profile`.
- The run summary measures the widest printed line and its tag characters before Grey Hack splits it (text-mesh-core's `TerminalOutput::measure_lines`), so a split line no longer looks within the limits.
- The `list.pop` and `list.pull` descriptions say "If the `list` is empty".
- A `benchmark` tool times a snippet: `setup` once, then `body` in a loop and the same loop empty, reporting the time per iteration without the loop's cost and the Grey Hack estimate per workload, or the measured game time with `in_game`.
- `report: "summary"` gives the widest line's visible characters and the most tag characters in one line as a share of the 256 and 2,048 allowed before Grey Hack splits a line.
- Overlap notes require glyphs to overlap vertically too, so text that `<voffset>` moves apart in one row isn't reported.
- The fill-row hint for short printed lines counts the line's rows and the gap: two rows with a 6 px gap at 7.26 px rows now suggest 3 rows, not 4, each with a visible character.
- Contact sheets put frame labels below each frame instead of over its top-left corner.
- `compare_region` past the reference picture's edges says it was clipped.
- The guide explains how fractional list and string indexes are cut toward zero, the terminal list's 10 px top and bottom space with the resulting line count per window height, and which part of a marked run `<mark>` covers.
- `compare_region` crops the `compare_image` picture before comparing and `compare_path` saves the comparison image; `images: "saved"` also omits the inline comparison image.
- `frames.sheet_path` saves the contact sheet as one PNG, and `frames.at_seconds` names times that show the same frame or come before the first frame.
- Work per frame in `performance` adds the 90th percentile and names the frame with the maximum and when it was shown, and leaves out only the program's first frame.
- `keys` entries take `repeat_seconds` with `until_seconds` to press a key at each interval, like tapping instead of holding.
- Block glyphs drawn over neighbouring block glyphs by less than half their width, as negative `<cspace>` does to close seams, are no longer reported as overlaps.
- `check` of a file in a project loads the project's other source files, so a file other programs `import_code` is checked as part of those programs instead of on its own; a program is still checked on its own.
- interactive sessions (`session_start`, `session_input`, `session_wait`, `session_end` and more) for runs, debugging and REPLs, with input, breakpoints, groups of a project's entries and Grey Hack (`in_game`);
- `run` with `programs` (one shared world), `breakpoints`, `watch`, `max_stops`, `keys`, `report` (`summary`: counts and layout notes; `styles`: also each line's styles; `ignore_overlaps`), `screenshot` (PNG drawn with Grey Hack's fonts, new `text-mesh-raster`) and `screenshot_path`, `frames` (a contact sheet or images of the terminal over the run) and `performance` (frame count, intervals and characters per frame, and each function's calls, self, total and waiting time in simulated and in-game runs from the new interpreter and message-hook profilers, runtime 1.1 `Launch.profile` and `ProfileReport`); `run_tests` (cases inline or from `cases_path`), `world`, `guide_search` / `guide_read`, `quick_fixes` / `apply_fix`, `game_setup_status`, `game_setup` (`--allow-game`) and `update_check`;
- in-game screenshots, frames, performance frame timing and session streams use images drawn by Grey Hack by default; an older hook or missing graphics device selects simulator images with a reason (greyhack and runtime 1.1);
- six Agent Skills, through the MCP Skills extension and `skill://` resources, installed with `greybel skill install`;
- `project` and `entry` for tools that take a program; empty optional text fields count as absent; an argument a tool doesn't declare fails; `build` warns about files longer than Grey Hack saves unless `build.split` is active, in which case it writes numbered source parts with source maps and reports their count.
- code tools skip every folder with a `.greybel-source-maps.json`, and `find_symbol` with a folder `path` searches only that folder; `build` and `transform` take `mode` as `greybel.json` spells it (`Uglify`; lower case still works); `guide_search` lists the sections with the most of the words first.
- terminal reports describe explicit `<br>` rows separately from rows made by width wrapping; `text-mesh-layout` records each row's cause.
- `api_reference` suggests close type and member names for unknown names.
- `build` lists every output file's Grey Hack character count against 160,000, including split parts and installers.
- `run` and `session_screen` take `terminal: "none"` for results without terminal text; `frames.folder` saves each selected frame as a numbered, timed PNG.
- `performance` warns when one replacement frame has several prints, counted through io 1.1 `OutputBatch` metadata, which real Grey Hack can show half drawn, and recommends one print per frame; diagnostics in the final batch after a frame do not trigger the warning. The guide explains how replacing prints share a batch and how to separate frames.
- In-world compilation rejects multiline string literals with Grey Hack's lexer diagnostic, while project builds continue to transpile them to `char(10)`.
- terminal report summaries describe gaps below short printed lines and the row count that reaches the minimum height; the guide and running skill include a dense one-print frame recipe.
- `run_tests` cases, inline or from `cases_path`, can override the global `timeout_seconds`.
- terminal reports merge identical diagnostics on consecutive lines; `report: "geometry"` adds per-line viewport top, drawn height and row count, with notes for excess height and window overflow.
- a debug run with no stops reports unreached statements, moved breakpoint lines and unresolvable requests; `api_reference` resolves a unique bare global or suggests qualified names.
- `frames.at_seconds` captures the frame on screen at each requested time for `run` and `session_screen`, including `separate` and `folder`; simulated `performance` prints a clearly labelled Grey Hack estimate based on measured per-workload ranges.
- `check` resolves absolute imports from the project folder, matching builds and the language server; shadow warnings name the outer variable's defining file and line.
- Breakpoints use the runtime's resolution against the compiled program, including function bodies, imported files and lines inside a multi-line statement, instead of the MCP's own parse; files the program doesn't run are reported. Stack frames use function names.
- `session_start`, `session_input`, `session_wait`, `session_end`, `session_pause`, `session_continue` and `session_step` take `terminal: "none"`; a zero-wait pause reports a pending stop instead of claiming the program is running.
- Terminal gap notes use drawn glyph bounds; `report: "geometry"` adds each line's drawn height, visible characters and tag characters, and simulated performance lists every workload's estimated multiplier.
- `build` takes `split: { active, maxChars }` to override `build.split`, including for a single file without `greybel.json`.
- `session_input` accepts the space key as both `" "` and `Space`; session replies report moved and rejected breakpoint resolutions as they arrive.
- `run` and `session_screen` take `images: "saved"` to save screenshots and frames without inline image content; their text lists the saved paths.
- `build` names the in-game folder used by `import_code`, including the generated resource folder for auto-compile; the building skill explains its permissions and output layout.
- `run`, `run_tests` and `session_start` name the world seed and whether it is shared or private; seed defaults for code, standalone files and `world` are explicit. `world` takes `action: "inspect" | "list" | "delete"`; delete refuses a running world unless `stop: true`.
- `report: "geometry"` lists each row's top, baseline and drawn glyph bounds; negative line-height diagnostics no longer report meaningless negative heights or false overflow. The guide documents bottom alignment with negative line-heights, and `poll_input` documents that suppressed calls do not restart its 250 ms interval.
- Excess-height diagnostics use the layout engine's font metrics and row positions, so dense rows that fit are not flagged while vertical-offset excess remains visible. Failing `run_tests` cases show a bounded terminal tail with omitted line and character counts.
- `performance` takes `function_limit` (0 for all) and `per_frame` to exclude startup-only functions; profiles record each function's latest call in runtime 1.1 and the message-hook schema. `run` and sessions take `locals` to choose whether stops list local variables; a paused `run` session leaves them out by default.
- `find_symbol` with a file path searches that file's complete import graph. Auto-compile resource folders use stable project-derived names across repeated MCP and CLI builds. The server reports the CLI's program version, and session id type errors explain that ids are numbers.
- `run` and `session_screen` share `region` and integer nearest-neighbour `scale` for screenshots and every selected frame. `greybel mcp call TOOL [JSON|@FILE]` calls tools without an MCP client, with image listing or `--image-folder` output and non-zero tool-error exits.
- The type analyzer warns when a dynamic-key map calls an unknown method, describes indexing and the map API, and retains object-map behavior. The guide documents positive `<voffset>` raising glyphs, negative offsets lowering them, which rows can add line height, and overlay recipes for both directions, plus Grey Hack's omission of whitespace-only marks moved backwards with `<pos>`.
- Saved screenshot and frame PNGs are written and flushed before `run` and `session_screen` return.
- With `ignore_overlaps: true`, terminal summaries leave out fill-row gap hints for lines that use negative `<line-height>`, including intentional zero-height overlays.
- `run` and `session_start` describe unavailable game execution: disabled game access returns a tool error, while an unresponsive hook fails `run` directly and ends a created session with the connection failure.
- Rust, TypeScript and C# transport batching preserves fragment offsets when a batch also contains whole frames, fixing order-dependent failures on large relayed messages. Runtime connection failures include the process exit, runtime log, or a bounded daemon log tail with its path when available.
- Split entry imports map to their generated part instead of another file's first line, and unmapped-line replies name the requested line. `greybel mcp call` accepts the server, world, daemon, message-hook and game-access options on either side of `call`.
- The guide documents the terminal's exact 0.7425 px line-spacing addition and held-key behavior for any-key `user_input` and `poll_input`; the API reference includes the same input rules. Simulated `performance` reports interpreter work per frame without awaited calls such as `wait` and input (io 1.1 `OutputBatch.work_microseconds`) and multiplies its median and maximum by each workload's Grey Hack slowdown, measured against the release simulator (62–254×; the earlier 3.9–24.2× came from a debug build).
- Reports compare a line's height with the layout engine's height for the same line without vertical offsets, minimum line height included, so overlays raised into earlier lines report no added height; `ignore_overlaps` also leaves out gap hints of `<voffset>` overlays.
- The guide documents `<scale>` (centered horizontal stretch with a scaled advance, checked in Grey Hack) and loop costs measured in Grey Hack: `for` over `range`, `while` with a counter and `for` over a list take the same time within 5%.
- `run` and `session_screen` take `compare_image` (PNG or JPEG) with `compare: "side"` or `"difference"` to add a side-by-side or difference image of a picture and the screenshot with the mean difference; `greyhack-terminal-video` adds `ImageComparison`.
- `frames` takes `from_seconds` and `to_seconds` to select frames from one time window of a long run.
- `terminal: "text"` keeps only terminal lines with letters or digits in `run`, sessions and failing `run_tests` cases, which also take `terminal`.
- The `keys` description lists modifier keys as reaching only any-key `user_input`, since `poll_input` ignores them in Grey Hack.

`session_start` with `stream` and `greybel execute --stream [PORT]` stream the terminal live over HTTP on 127.0.0.1: Motion JPEG for browsers, VLC and OBS, YUV4MPEG2 for VLC and ffmpeg (new `greyhack-terminal-video`); `session_screen` with `frames` shows the frames since the previous call. `session_pause` and `session_continue` freeze and resume normal sessions through runtime 1.1 `Launch.pausable` without compiling debug statements. `greybel execute --screenshot FILE` saves the terminal image. Simulated runs report output beyond Grey Hack's 160,000-character limit. `poll_input` receives keys in the web editor and VS Code (io 1.1 `PollKey`), as in Grey Hack's terminal. In the CLI terminal, `poll_input` returns the latest key pressed since the previous poll instead of one queued key per poll.

**Upgrade:** `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`; `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
- `timeout_seconds` counts from the program's start, so preparing the world and uploading assets no longer uses it up; the runtime reports the start after both (`Host::report_program_start`).
- Concurrent `run`, `benchmark` and `run_tests` calls with `in_game: true` take turns, and a call that waited says so, so overlapping game runs no longer distort each other's timings.
- `build` without `output` returns the code only up to 20,000 characters; a larger build goes to a temporary folder and the reply lists its files.
- The guide notes that `range` counts down when its end is below its start, and that an opaque `<mark>` hides letters placed over it with `<pos>`.
- `run` and `session_screen` take `text_path`, which saves the printed lines with their tags and without wrapping; `scale` accepts 0.1 to 16, averaging pixels below 1 for overviews; `run_tests` takes `terminal_on_pass` for the terminal text of passing cases.
- Overlap diagnostics leave out glyphs that draw nothing (alpha 0 and no or a transparent `<mark>`), and `report: "geometry"` notes rows whose glyphs reach into the next row.
- `line_profile` works for `in_game` runs: the message hook times each source line, reading the clock only when the line changes and leaving waits and the game's pauses between execution slices out (greyhack 1.1 `CreateContextRpc.profile_lines`, `ContextProfileRpc.lines`).
- `game_setup_status` reports `terminalAreaText` with the running game's terminal text area for a new, a maximised and the largest open window (greyhack 1.1 `TerminalSizeRpc`), and the guide gives the default sizes and how `<scale>` and `<mark>` treat block glyphs.
- `build` sums up assets and installer scripts (count, characters, the largest, one example in-game asset path and the `#envar ASSET_FOLDER` value) and lists them all with `list_files`.
- `performance` reports the widest printed line and the one with the most tag characters across all frames against Grey Hack's 256 and 2,048 split limits.
- Benchmark errors name the line in `setup` or `body` instead of the generated program; in-game `performance` with `frames` states the image coverage once; rows made only with `<br>` are no longer listed as diagnostics; the split diagnostic and the lines table say which numbers are terminal lines and which printed lines.
- `check`, `run` and `build` list the project's `#envar`/`#if` values (build values for `check` and `build`, run values for `run`), and `check` analyses with the build values.
- Without `code`, `path` or `project`, tools use the project of the `greybel.json` in the current folder, so `build({})` builds it.
- `run_tests` cases may name their own `path`, so one cases file can test several programs.
- `api_search` lists an exact name first, then names starting with or containing the query as a word, and says when no name equals the query.
- A failed breakpoint condition is shown with the stop it caused, and debug runs say when a breakpoint moved to another line.
- `line_profile` is documented for in-game runs too, and its output says that the frame times include its slowdown.
- Tool schemas list string enum values inline (`enum: ["inline", "saved"]` with each value's description), so a client that checks arguments names the allowed values instead of the Rust type.
- `guide_read` with only `section` finds that section in whichever chapter has it.
- Runs with `keys` list when the program read each key: time, frame and the `poll_input` calls that returned it.
- `performance` names the frame and printed line with the most visible and tag characters and counts lines within 32 tag characters of the 2,048 limit.
- In-game frame image coverage explains that Grey Hack draws once per game frame, so a frame printed while it is still drawing the previous one has no image.
- `path` values that look like file paths are reported with the full absolute path when the file doesn't exist, instead of a shortened preview meant for code passed as `path`.
- `check` counts hints and lists them only with `hints: true`.
- Run results separate problems (`Diagnostics:`) from notes on where images came from and what was saved (`Notes:`); `frames.count` explains that in-game runs have images only of frames Grey Hack drew.
- `frames.changes` lists the changed pixels and pixel rows between selected frames and marks two Grey Hack images of the same printed text that differ as flicker; with `images: "saved"` it can report only these figures.
- `run_tests` runs its cases in Grey Hack with `in_game: true`, one after another, and each case takes `keys_from`.
- `find_references`, `describe`, `call_hierarchy` and `rename` with a file `path` find a symbol defined in a file it includes or imports.
- Glyphs over another terminal line are explained once, followed by the line pairs, instead of with every pair.
- Run results name one asset's in-game path, and when a program's `File` finds nothing where an asset with the same file name lies at another path, they say where that asset is. `code` snippet runs write the project's assets only with `assets: true`.
- `world` takes `path` to list the files below one folder, on a network computer or the player's.
- `run_tests` cases take `terminal` to show or omit their own terminal text.
- `game_setup_status` with `--allow-game` adds `mcpGameText`: the port in-game runs use and whether the message hook answers there.
- When the message hook stops responding, in-game `run`, `benchmark` and `run_tests` results say when it last responded and for which tool.
- In-game `performance` reports how long Grey Hack's terminal took to draw the output batches (greyhack 1.1 `TerminalLayoutRpc`, runtime 1.1 `GameLayout`).
- `keys_from: {"output": …}` says it matches the visible text without rich-text tags; `compare_path` says it is where the comparison image is saved, not the picture to compare with; the setup status says the message hook installed in the game listens on its port, beside `mcpGameText`'s port of this server.
- A single-line `if` followed by `else if` (`if a then b else if c then d`), which Grey Hack rejects, reports `a single-line 'if' can't continue with 'else if'` with a hint to write a block, instead of an error about `then`.
- The Grey Hack estimate adds a canvas workload, a raycast frame drawn on a terminal extension canvas, at 13–16× (a Doom-style canvas renderer measured 26 ms of work per terminal update in the game against 1.6 to 2.0 ms per frame in the simulator); the guide notes that encoding commands call by call, such as `gfx.blit`, measured 30–40×.
- `run` with `in_game: true` and `performance` reports the work Grey Hack measured per terminal update (the time it ran the program since the previous update, without waits), and `frame_work` lists it.
- `run`, sessions and `run_tests` default to `terminal: "auto"`: the full text unless more than 8 lines have no letter or digit, as a picture drawn with glyphs does, which then shows only the lines with letters or digits and how to see the rest.
- `find_symbol` and `document_symbols` cover Greybel's library modules (`greybel:util`, `greybel:canvas`, `greybel:terminal`); `include_code` shows a library function's code.
- `guide_read` accepts the `chapter > section` form `guide_search` lists, and the key `at_seconds` description points to `keys_from` for programs that load before their first frame.
