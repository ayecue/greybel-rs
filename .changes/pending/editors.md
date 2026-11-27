---
rs/greybel-type-analyzer: major
rs/greybel-lsp: patch
rs/greybel-mcp: minor
rs/greybel-documents: minor
rs/greybel-documents-fs-provider: patch
ts/greybel-vs: patch
rs/greybel-builder-stdio: none
rs/greybel-documents-host-provider: none
rs/greybel-documents-memory-provider: none
rs/greybel-interpreter: none
rs/greybel-ms-intrinsics: none
rs/greybel-transpiler: none
duplex/terminal: minor
rs/greyhack-terminal-web: minor
ts/greyhack-terminal-web: minor
ts/greybel-editor-web: minor
rs/greybel-api-reference: major
rs/greyscript-meta: patch
rs/miniscript-meta: patch
---

- Hovers, completions, signature help, inlay hints, the call hierarchy and code actions cover every program a file belongs to; differing types show `(when run from main.src)`.
- The outline lists exports, enum members, `type` statements and assignments in `switch`; references and the call hierarchy of an exported function, from `export` or a `module.exports` map, include member accesses in importing files.
- A created file no longer starts a workspace search: the language server reads the file, or searches a created folder, and registers its file watchers dynamically. Workspace searches are about five times faster.
- The terminal works without WebGL2: software painting with `text-mesh-raster` (terminal 1.1 `Paint`).
- Web editor: builds projects with ZIP download, opens and saves folders (Chromium), and allows language-server requests 30 s.
- The guide explains that each printed line is at least 20 pixels high and that rows joined with `<br>` follow `<line-height>`; `atan` describes its two-argument form.
- **Upgrade:** `Analyzer::signature_help` returns `Vec<SignatureHelp>`; `greybel_api_reference::reference()`, `search()` and `render()` are methods of `ApiReference::instance()`.
