---
duplex/api-reference: minor
rs/greybel-api-reference: minor
ts/greybel-api-reference-web: minor
ts/greybel-api-reference-site: minor
rs/greybel-type-analyzer: minor
rs/greybel-core: patch
rs/greybel-mcp: minor
---
# Greybel libraries tab

- The API reference has a third tab, "Greybel libraries", with a page for each module Greybel ships (`greybel:admin`, `greybel:canvas`, `greybel:terminal` and `greybel:util`; the internal `greybel:termbase` codec modules are omitted). A page shows the module's summary, its `#import` line, its exported functions with their signatures and descriptions and the types the module declares, such as `CanvasColumn` and `TerminalSize`. Everything comes from the modules' code through the type analyzer: the doc comment that starts the file, the functions' written types and doc comments, and the `type` statements, so nothing is written twice. A module listed after new ones appears without changes to the reference.
- Greybel's classes `admin`, `adminNetwork` and `adminComputer` move from the API tab to `greybel:admin`'s page, with their descriptions and examples.
- The API and libraries tabs share one search and tag filter. The tag filter lists only tags of the API tab's entries, so the `greybel` tag of the admin classes is no longer offered.
- The pages of `greybel:util`, `greybel:canvas` and `greybel:terminal` start with a runnable example program, every function a player calls has an example, and the descriptions say how the modules fit together (check `greybel.is_available`, upload images once, draw and `gfx.present` per frame). Examples come from `@example` blocks in the modules' doc comments; example code retains its indentation, and a file's opening doc comment can carry one, which import hovers show too. Links to library entries open the libraries tab, and the guide chapter "Greybel libraries" links its functions and types there (`#GREYBEL:CANVAS_COLUMNS`, `#CANVASCOLUMN`). A copied link to a library function carries `tab=libraries`, which the reference site reads, with its own title and description.
- Protocol `api-reference` 1.1 adds `Overview.libraries`, `Entry.module` (the module whose page shows a type), and `Section.alias`, `Section.binding` (such as `gfx`) and `Section.exports` (such as `admin | null`).
- MCP `api_search` and `api_reference` cover the library entries: `api_reference` takes `greybel:canvas` (the page with its types), `gfx.blit` or `CanvasColumn`, and a bare global name prefers the game's API, so `poll_input` stays `general.poll_input`.
- Type analyzer: a `type` statement's doc comment and the comments above its members describe the type and its members in hover, including aliases; `SemanticModel::type_definitions` lists the `type` statements as written, and `Analyzer::file_description` returns the doc comment that starts a file. The parser retains the comments inside a `type` statement's body.
