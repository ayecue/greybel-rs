---
rs/text-mesh-core: minor
rs/text-mesh-raster: minor
rs/greyhack-terminal-text: minor
rs/greyhack-terminal-web: patch
rs/greybel-mcp: minor
rs/greybel-io: minor
rs/greyscript-intrinsics: patch
rs/greybel-cli: minor
rs/greybel-runtime-web: none
rs/greybel-runtime-stdio: none
rs/text-mesh-webgl: none
---

The MCP `run` tool notes rich-text tags Grey Hack shows as text or changes. `report` adds each terminal line's styles and layout notes (wrapping, text past the window's edges, overlapping glyphs, split and scrolled-out lines); `screenshot` adds a PNG of the terminal window drawn in software with Grey Hack's fonts and TextMesh Pro rendering (new `text-mesh-raster`, matching Unity's captures to at least 99.5% of pixels per line). `TextComponent::inspect` lists the tags TextMesh Pro shows as text or changes; `TerminalView` moved from `greyhack-terminal-web` to `greyhack-terminal-text`.

`greybel execute --screenshot FILE` (with `--window-width` and `--window-height`) saves the same image. Simulated runs report output Grey Hack's 160,000-character output limit discards: `Stdout::report_output_limit` and `Screen::report_output_limit` in `greybel-io`, called by the game terminal's output batching; the CLI prints a warning and MCP `run` adds a note.
