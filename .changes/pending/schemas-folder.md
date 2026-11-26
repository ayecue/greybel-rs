---
rs/greybel-project: major
rs/greybel-mcp: none
rs/greybel-cli: none
rs/greybel-lsp: major
rs/mono-regex: none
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
---

`greybel.json` is described by the typedef schema `schemas/greybel/1.0.schema`, its only source; no JSON Schema is generated or published. typecast-macros' `include_schema!` generates `greybel-project`'s types and their JSON codec from it. `Manifest::parse` reads a `greybel.json` with typecast-json: omitted settings take their defaults, values are checked against their bounds, an unknown setting, diagnostic code or syntax feature fails, and the error names the path, line and column (`` `build.installer.maxChars` at line 1, column 41: below the minimum of 1000 ``); extensions lose their dots and an empty output name is dropped as before. `diagnostics` and `syntax` are records keyed by the generated `DiagnosticCode` and `SyntaxFeature` enumerations (written in kebab-case), read through `DiagnosticSettings` and `SyntaxSettings` (`Manifest::diagnostic_settings`, `Manifest::syntax_settings`). Profiles are `Profile { extends, build, run }` with `BuildSettingsOverlay`/`RunSettingsOverlay`; `with_profile` applies them, struct settings changing by field and records by key, and a profile's settings are checked when the file is read. `Manifest::schema()` and the schemars dependency are removed. A `$schema` key is still accepted and ignored (`Manifest::schema`). `format.indentationSpaces` must be between 1 and 16. The language server reads diagnostic codes and syntax features of editor settings leniently, skipping the ones it doesn't know. Tests fail when the schema's codes and features differ from the analyzer's and the parser's. greybel-vs-assets writes the schema-decided parts of the settings greybel-vs mirrors from the schema's `vscode_*` tags into its `package.json`.

`Project::open(document, OpenOptions { folder, profile, read })` opens a project in one step: the nearest `greybel.json` above the document (or the defaults), the profile, and the `#envar` values of builds and runs. It replaces `Project::read`, `discover`, `with_profile`, `read_variables` and `variable_files`. `Project` gains `folder` (the folder of `greybel.json`, else the opening's) and `build_variables`/`run_variables`, so `transpile_settings`, `build` and `launch` no longer take variables, and `resolve`, `entries` and the new `output` no longer take a folder. The CLI, the MCP, VS Code and the web editor open projects this way instead of each repeating the steps.

VS Code and the web editor read `greybel.json` with greybel-project's TypeScript package instead of asking the language server: the language server no longer handles `custom/project`, since reading project settings isn't a language server's job. VS Code's **Create greybel.json** writes the package's `BaseManifest`; a project without `greybel.json` takes the VS Code settings, and settings that don't match the schema are reported as such. The defaults, values with their descriptions and map keys of the `greybel.*` settings that mirror `greybel.json` are written into greybel-vs's `package.json` from `schemas/greybel` by greybel-vs-assets' tests. VS Code reports what greybel-project rejects in an open `greybel.json` at its line and column; both editors find the settings that mirror `greybel.json` with greybel-project's `VsCodeSettingTable`, and the web editor completes and describes `greybel.json` from the generated classes' metadata. Neither ships nor serves a JSON Schema.

The new TypeScript package `greybel-project` reads a project's `greybel.json` in TypeScript as greybel-project in Rust does. Its classes (`Manifest`, `BuildSettings`, `RunSettings`, their overlays, `DiagnosticCode`, `SyntaxFeature`, …) and their JSON codec are generated from `schemas/greybel` by greybel-project's Rust tests (`src/manifest.generated.ts`). `ManifestText` reads a file with typecast-json and reports a problem with its path, line and column, and `ManifestText.write` writes a manifest's JSON; `ProfileChain` applies a profile's overlays; `Project.open` finds the nearest `greybel.json` above a document (or takes a fallback), applies a profile and reads the `#envar` files of builds and runs, and the project makes greybel-builder's `Build`/`TranspileSettings` and greybel-runtime's `Launch`/`Environment` with them; `BaseManifest` writes a new project's `greybel.json`; `VsCodeSettingTable` lists the greybel-vs settings that mirror `greybel.json` values, from the fields' `vscode_*` tags. A fixture written by greybel-project's Rust tests checks that both read the same cases to the same JSON.
