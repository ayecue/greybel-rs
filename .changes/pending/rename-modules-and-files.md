---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

Renaming a module reaches the files that import it, and moving a file corrects the import paths.

- Renaming the variable exported by `module.exports = Name` also renames each `#import Name` that repeats the name, its uses there, and a `@type` or `@vtype` of that name in the same file with its uses in annotations. An import under another name is unchanged. References list the same places.
- The language server responds to `workspace/willRenameFiles` for files and folders with the edits of `#import`, `#include` and `#inject` paths in files importing a renamed file and in the renamed files themselves. `import_code` paths are not changed, as they refer to files in the game.
