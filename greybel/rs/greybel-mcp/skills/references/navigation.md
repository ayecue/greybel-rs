# Navigating and refactoring a project

These tools analyse every script of the project (the folder of the nearest `greybel.json`, else the given folder) the way the editor does, skipping the configured build output and any folder with a `.greybel-source-maps.json`. Pass `path` as a file or a folder of the project.

## Finding code

- `document_symbols` with a file `path`: the file's functions, variables, member assignments (`App.utils.format`), classes, enums and types as a tree, with types and lines. Start here to learn a file.
- `find_symbol` with `query`: symbols whose name contains it across the project, with kind, full name, type, location and description; `include_code: true` adds each one's code. `utils.form` matches name paths. It also finds the functions of Greybel's library modules, such as `scene.Image.blit` in `greybel:scene`, and `include_code` shows the command line each one prints; `document_symbols` with `path: "greybel:scene"` lists a module's symbols, and `find_symbol` with that `path` searches only that module.
- `describe`: a symbol's type or signature, documentation and definition, as the editor's hover shows it.
- `find_references`: up to 200 uses of a symbol across the project, with their lines; the result reports how many more were found.
- `call_hierarchy` with `direction: "callers"` or `"callees"`: the functions that directly call a function, or that it directly calls, with the call sites.

`describe`, `find_references`, `call_hierarchy` and `rename` take the symbol either by `symbol` or by `path`, `line` and `column` (one-based):

- A name path joins members with dots (`App.utils.format`) and puts a function's locals after its name (`main.count`).
- After `#import game from "game.src"`, `game.shoot` names `shoot` in `game.src`.
- When a name matches several symbols, the tool lists them with their locations; repeat the call with `path`, `line` and `column` of the one you mean.

## Renaming

`rename` with `new_name` renames a symbol and every use across the project, including `@param` tags, and writes the files. Call it with `dry_run: true` first and check the listed edits. Map keys read as strings, such as `obj["name"]`, and code outside the project aren't renamed; find them with a text search.
