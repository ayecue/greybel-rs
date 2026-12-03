---
rs/greybel-project: major
rs/greybel-mcp: none
rs/greybel-cli: none
rs/greybel-lsp: major
rs/duplex-cs: none
rs/duplex-driver-memory: none
rs/duplex-driver-web: none
rs/duplex-macros: none
rs/duplex-protocol: none
rs/duplex-ts: none
rs/greyhack-world-storage: none
ts/greybel-vs: minor
ts/greybel-editor-web: minor
ts/greybel-api-reference-site: patch
ts/greybel-project: minor
rs/greybel-lsp-stdio: major
---

- `greybel.json` is defined by the typedef schema `schemas/greybel/model.schema`; no JSON Schema is generated or published. `greybel-project` (Rust, and the new TypeScript package) reads it with typecast-json: defaults apply, values are checked against their bounds, unknown settings, diagnostic codes and syntax features fail, and errors name the path, line and column. A `$schema` key is accepted and ignored; `format.indentationSpaces` is 1–16.
- `build.split` (`{ "active": false, "maxChars": 160000 }`) splits oversized build output at line breaks into files joined by `import_code`; VS Code exposes the same settings as `greybel.transpiler.split.active` and `.maxChars`.
- `build.assets` (`{ "files": [], "exclude": [], "ingameFolder": "assets" }`) copies data files matching glob patterns unchanged into the game: builds write them into the output folder, the installer and in-game deployments, and runs write them into the simulated world or onto the player's computer before the program starts. Each must be text of at most 160,000 characters, every pattern must match, and programs find the folder through `#envar ASSET_FOLDER`. VS Code exposes them as `greybel.transpiler.assets.files`, `.exclude` and `.ingameFolder`, and the web editor accepts files matching the patterns. A `.greybel-assets` record of uploaded assets and their content hashes in each asset folder makes launches and in-game builds write only changed assets and delete removed ones (message-hook protocol 1.1 `ReadFileRpc` and `DeleteFileRpc`).
- `run.features` (default `["terminal-extension"]`) lists the Greybel features a simulated run enables; the `Feature` enum names them. An empty list runs with a vanilla Grey Hack terminal: no terminal-extension command responses or execution, `greybel.is_available` returns 0 and command lines print as text, so a program's fallback can be tested. VS Code exposes it as `greybel.features`.
- `Project::open` / `Project.open` open a project in one step: the nearest `greybel.json`, the profile and the `#envar` values. The CLI, MCP, VS Code and the web editor use it.
- VS Code and the web editor read `greybel.json` with greybel-project; the language server no longer handles `custom/project`. VS Code reports invalid values at their line and column, the web editor completes and describes `greybel.json`, and both start a new one from `BaseManifest`. A project without `greybel.json` uses its defaults.
- Language-server settings are defined by `schemas/language-server` and reuse `greybel.json`'s source settings: `{ "source", "features", "inlayHints" }`. A section the server can't read is reported, and the previous settings remain.
- **Upgrade (greybel-lsp settings):** `fileExtensions` → `source.extensions`; `strictMode`, `syntax` → `source.*`; `typeAnalyzer.exclude`, `.diagnostics` → `source.exclude`, `.diagnostics`; `transpiler.beautify.*` → `source.format.*` (`keepParentheses` → `retainParentheses`); `formatter`, `autocomplete`, `hoverdocs`, `diagnostic` → `features.formatting`, `.completion`, `.hoverDocumentation`, `.diagnostics`; `typeAnalyzer.inlayHints` → `inlayHints`. Rust `greybel_lsp::Settings` is `LanguageServerSettings`.
- **Upgrade (greybel-project):** `Project::read`, `discover`, `with_profile`, `read_variables` and `variable_files` are replaced by `Project::open`; `Manifest::schema()` is removed; `diagnostics` and `syntax` are records keyed by `DiagnosticCode` and `SyntaxFeature`.
- Project-relative paths in `greybel.json` (`entries`, `exclude`, `build.output`, `build.outputName`, `build.assets`, `build.variables.files`, `run.variables.files`, and the same in profiles) must use `/` and must not start with a drive letter, also on Windows; a `\` or `D:` path is reported as an error naming the setting.
