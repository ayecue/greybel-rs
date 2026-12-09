---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
rs/greybel-mcp: patch
---

- Find references of an exported function, class or value lists its uses in every file that imports it with `#import {name}` or `#import {name as alias}`, also through a file that exports it again, and the type annotations that name a class; it gives the same list from the declaration, an import or a use, in editors and in the MCP `find_references` tool.
- Renaming an exported name renames it in `#import {name}`, in the uses and type annotations of the importing files and in files that export it again, and renames only the imported name in `#import {name as alias}`; renaming it from an import or a use in an importing file renames only that file's name, as `#import {name as new_name}`.
