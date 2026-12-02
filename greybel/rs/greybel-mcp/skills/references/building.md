# Projects, imports and builds

## `greybel.json`

A project is the folder of a `greybel.json`. `entries` lists its programs, `extensions` the suffixes an import may omit (`src`, `gs`, `ms`), and `build`, `run`, `diagnostics`, `syntax`, `strictMode` and `profiles` the settings of the tools. `greybel init` in a terminal creates a minimal one. Read the `tools` chapter of the guide for every setting.

## Splitting code over files

| Form | What it does | When to use it |
|---|---|---|
| `#include "lib/version.src"` | Inserts the file at this point; it shares the including file's scope | Constants and helpers that belong to the including file |
| `#import util from "lib/util.src"` | Runs the file once as a module and binds `util` to what it exports (`export twice = function(n)`, or `module.exports = {...}`) | Libraries with their own scope and a public interface |
| `#include type "lib/types.src"` | Reads only type declarations, for the analyzer | Sharing types without code |
| `import_code("lib/extra.src")` | Grey Hack's own import: the file stays a separate file in the game and its definitions join the importing program | Files that must remain separate in the game, such as to stay under its file size limit |

`#include` and `#import` are Greybel's: a build puts their code into the built file. Paths are relative to the importing file, or absolute from the project folder. In the game, a file imported with `import_code` can't import another one with `import_code`; a build moves nested imports into the entry file. The `greybel` and `greyscript` chapters of the guide cover the details.

## Grey Hack's file size limit

Grey Hack saves at most 160,000 characters per file. `build` reports each output file's character count against that limit, including split parts and installers, and warns about every file above it. Counts use Grey Hack's UTF-16 character count. Split a large program over `import_code` files, or build with `mode: "Uglify"`.

For automatic split output, set `build.split` in `greybel.json` to `{ "active": true, "maxChars": 160000 }`. It is off by default; `maxChars` defaults to 160,000. Oversized files are cut at line breaks into parts such as `main.1.src`, joined with `import_code`. A single line over `maxChars` fails the build.

## Assets

Data that a program reads at run time, such as maps, level tables or pictures encoded as text, belongs in assets rather than in the code, so it doesn't count against a script's 160,000 characters. Set `build.assets` in `greybel.json`, such as `"assets": { "files": ["maps/*.txt", "gfx/**"], "exclude": ["gfx/draft/**"], "ingameFolder": "assets" }` inside `build`.

`files` and `exclude` are glob patterns relative to the project folder; every pattern in `files` must match a file, and each asset must be text of at most 160,000 characters. `ingameFolder` (default `assets`) is relative to `ingameDirectory`, or absolute; each asset uses its project-relative path below it, so `maps/e1m1.txt` becomes `/root/assets/maps/e1m1.txt`. Programs find the folder with `#envar ASSET_FOLDER`, which ends in `/`; `build` prints the asset count, one example in-game path and the project's `#envar` values (`list_files: true` lists every asset and installer script), and `check` and `run` list the values too:

```greyscript
map = get_shell.host_computer.File(#envar ASSET_FOLDER + "maps/e1m1.txt").get_content
```

A build writes the assets into its output folder at the same relative path and adds them to the installer; the `build` result lists each one with its character count. `run`, sessions and `run_tests` write them into the simulated world before the program starts, and `in_game: true` writes them on the player's computer. Each asset folder contains `.greybel-assets`, Greybel's record of the assets it uploaded and a hash of each one's content. A launch or in-game build writes only new or changed assets, deletes the assets the project no longer has (only those the record lists, never other files), and reports `Assets: 3 written, 114 unchanged, 1 deleted.` An in-game asset edit remains until its project file changes; delete `.greybel-assets` to upload every asset again. An older message hook gets every asset each time. Simulated runs start as a normal user by default, who can't read `/root`: use an absolute `ingameFolder` in the user's home, such as `/home/test/assets`, or `run.user: "Root"`.

## `build`

`build` with the entry `path`, or a `project` (with `entry` for one of its `entries`, without for all of them), builds it and what it imports for the game. Without `output`, it returns the built files' code (`--- main.src`, then its code, per file) up to 20,000 characters, and writes a larger build to a temporary folder whose files the reply lists; with `output`, it writes them into that folder together with `.greybel-source-maps.json`, the source map of each built file.

- `mode`: `Default` (source without comments), `Uglify` (minified, shortest output) or `Beautify` (formatted), spelled as `build.mode` in `greybel.json`; defaults to the project's.
- `installer` (default on): adds installer scripts that recreate the build's files in the game, for a build too large to paste in one file.
- `split`: `{ "active": true, "maxChars": 160000 }` overrides `build.split`, including for a single-file build without `greybel.json`. `active` enables or disables splitting; an absent `maxChars` uses the project value.
- `ingame_directory` (default `/root/`): the base in-game folder for the build. With auto-compile on (the default), the installer creates a generated resource folder below it, such as `/root/0FRI2`, and `import_code` paths use that folder. The folder name is a stable hash of the in-game directory and project entry paths, so rebuilding the same project reuses it while different projects get different names. Local output files retain their relative paths; the `build` result names the exact in-game folder and why it is used. With auto-compile off, `import_code` paths use `ingame_directory` directly.

A build writes Greybel's syntax features as plain GreyScript, so the output compiles in Grey Hack. When the installer runs as a normal user, Grey Hack cannot create folders in `/root`; set `ingame_directory` to a folder under that user's home, such as `/home/test/myprogram`, or run with `run.user: "Root"`.

## Positions in built files

The game names lines of the built files, such as `error at line 1234` of `/root/main.src`, and those lines differ from the source once `#include`, `#import` or syntax features are built. `source_position` with the built `file` (its path in the output folder or in the game) and the `line` returns the source file and line it came from, with the line's code:

```json
{ "file": "/root/main.src", "line": 1234, "output": "build" }
```

`output` defaults to the folder of a local `file`, else the project's `build.output`. `import_into_game` excludes `.greybel-source-maps.json`. Positions from `run` and sessions already name source lines, also in the game; only the game reports no column, so in-game locations end in `:1`.

## `transform`

`transform` rewrites `code` with one of the same three modes, without resolving imports. Use it to format or minify a snippet; use `build` for programs. `obfuscation` and `excluded_names` override the project's name-uglification settings, and `profile` selects a project profile.
