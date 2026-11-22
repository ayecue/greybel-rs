# Schemas

typedef schemas that the Rust and TypeScript code is generated from, like [`protocols/`](../protocols/) for protocols.
Each folder holds the versions of one schema (`<major>.<minor>.schema`). Edit the schema, then run
`cargo reman generate --since HEAD`.

| Schema | Generated |
|---|---|
| [`greybel/`](greybel/): a project's `greybel.json` | Rust: `greybel-project`'s types and their JSON codec, by typecast-macros' `include_schema!` in `src/manifest/types.rs`. TypeScript: `greybel/ts/greybel-project/src/manifest.generated.ts`, by greybel-project's `tests/ts.rs`. greybel-vs's `package.json`: the schema-decided parts (defaults, values and their descriptions, bounds, map keys) of the settings named by the `vscode_setting`, `vscode_section` and `vscode_format` tags, by greybel-vs-assets' tests. greybel-vs and the web editor read the generated classes' metadata (doc comments, value types, tags) at run time: `VsCodeSettingTable` for those settings, and the web editor's completion and hovers. |

Doc comments become the doc comments of the generated types, the editors' hover texts and the descriptions of
setting values; defaults are the defaults of every reader. The members of `DiagnosticCode` and `SyntaxFeature` must
be the analyzer's diagnostic codes and the parser's syntax features; `greybel-project`'s tests fail when they differ.
