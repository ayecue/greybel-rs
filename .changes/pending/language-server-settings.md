---
rs/greybel-lsp: major
rs/greybel-lsp-stdio: major
rs/greybel-project: major
ts/greybel-project: minor
ts/greybel-vs: patch
ts/greybel-editor-web: patch
---

greybel-lsp's settings are declared in the typedef schema `schemas/language-server/1.0.schema` and reuse the source settings of `greybel.json` instead of a copy under VS Code's names. The `greybel` section is `{ "source": { "extensions", "exclude", "strictMode", "syntax", "diagnostics", "format" }, "features": { "formatting", "completion", "hoverDocumentation", "diagnostics" }, "inlayHints": { "variableTypes", "parameterNames", "parameterTypes", "returnTypes" } }`, with the defaults of `greybel.json`. Values are validated as `greybel.json` validates them; a diagnostic code or syntax feature the server doesn't know is skipped. The server reports a section it can't read with `window/showMessage` and keeps its previous settings, where it used all defaults before. `initializationOptions.dialect` is `miniscript`, `greybel` or `greyscript`.

`greybel.json`'s source settings are the struct `SourceSettings`, written at its top level as before: Rust `Manifest::source` (`manifest.source.extensions`, `manifest.source.diagnostic_options()`), TypeScript `manifest.source`. greybel-vs answers the server's `workspace/configuration` with these settings, made from its extension settings, instead of sending its `greybel` section; the web editor sends them for its `greybel.json`, now with the default feature switches.

Upgrade notes: an editor configuring greybel-lsp writes the new section: `fileExtensions` (text or list) becomes `source.extensions` (list), `strictMode` and `syntax` move into `source`, `typeAnalyzer.exclude` and `typeAnalyzer.diagnostics` become `source.exclude` and `source.diagnostics`, `transpiler.beautify.keepParentheses`, `.indentation` and `.indentationSpaces` become `source.format.retainParentheses`, `.indentation` and `.indentationSpaces`, `formatter`, `autocomplete`, `hoverdocs` and `diagnostic` become `features.formatting`, `.completion`, `.hoverDocumentation` and `.diagnostics`, and `typeAnalyzer.inlayHints` becomes `inlayHints`. Rust `greybel_lsp::Settings` and its parts are now `LanguageServerSettings`, `FeatureSwitches`, `InlayHintSwitches`, `InitializationOptions` and `Dialect`.
