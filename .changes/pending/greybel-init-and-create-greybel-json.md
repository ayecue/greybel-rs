---
rs/greybel-project: minor
rs/greybel-lsp: minor
rs/greybel-cli: minor
ts/greybel-vs: minor
ts/greybel-api-reference-site: patch
---

`greybel init` and the VS Code command **Greybel: Create greybel.json** create a project's `greybel.json` with its schema, its entry (`main.src` or the folder's only GreyScript file, or `--entry`) and the default seed. The schema is hosted at `https://documentation.greyscript.org/greybel.schema.json`. The language server handles `custom/new-manifest` with the file's text.
