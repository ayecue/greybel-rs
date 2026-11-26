---
ts/greybel-editor-web: patch
---

On a busy machine the language server no longer fails its first requests with "Request timed out": requests may take 30 s instead of the LSP client's 3 s default. Completions and hovers in `greybel.json` no longer come up empty when the editor had not parsed the file up to the cursor yet.
