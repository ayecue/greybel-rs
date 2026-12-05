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

A build writes the assets into its output folder at the same relative path and adds them to the installer; the `build` result lists each one with its character count. `run`, sessions and `run_tests` write them into the simulated world before the program starts, and `in_game: true` writes them on the player's computer. Each asset folder contains `.greybel-assets`, Greybel's record of the assets it wrote, one `<md5> <path>` line per asset. A launch or in-game build compares each asset's MD5 with the file in the game, writes only missing or different ones (an asset edited in the game is written again), deletes the assets the record lists that the project no longer has (never other files), and reports `Assets: 3 written, 114 unchanged, 1 deleted.` Greybel's deploy script does this writing as a program the player runs, so in-game builds, imports and assets work in multiplayer too. With `"bundle": { "module": "src/assets.src" }` inside `build.assets`, the assets go into the game joined into files of at most 160,000 characters (`.greybel-bundle.1` and so on, filled in path order; an asset is never split), so a deploy writes few large files instead of many small ones; the build and every run generate `module` first, which exports `read(path)`: `#import assets from "assets.src"` then `assets.read("maps/e1m1.txt")` returns the asset's content, or `null`. Its first line marks it as generated, and a build refuses to replace a file at that path without the mark. Simulated runs start as a normal user by default, who can't read `/root`: use an absolute `ingameFolder` in the user's home, such as `/home/test/assets`, or `run.user: "Root"`.

Pictures belong in `build.pack` instead: it turns PNG files into upload files of terminal-extension image commands, DEFLATE-compressed, which `greybel.upload` sends to the terminal as one transaction. Doom 31's 625 pictures (2.3 million pixels) take 2,317,188 characters as `scene.Image.create` lines, 1,804,786 packed at level 0 and 298,883 at level 9. An entry inside `build`, such as `"pack": [{ "files": ["art/walls/*.png"], "palette": "art/palette.txt", "output": "walls.pak", "module": "src/art/walls.src", "firstImage": 100, "level": 9 }]`, reads the PNGs in sorted path order as images `firstImage`, `firstImage + 1` and so on, maps each pixel to the `palette` file's `RRGGBB` or `RRGGBBAA` color (a fully transparent pixel to its color with alpha `00`; a color missing from the palette is an error naming the file and pixel), and writes upload files of at most 160,000 characters next to the assets: `walls.pak`, `walls.2.pak` and so on. It also writes `module`, a GreyScript file exporting `FILES` (the upload files' in-game paths) and `IMAGES` (each PNG path's image as `scene.Image.reserve(id, width, height)`), before transpiling, so a program imports it and draws the images without handling ids, such as `view.add_sprite(walls.IMAGES["art/walls/brick.png"], 0, 0)`; a build refuses entries whose ids overlap, and a second image with a reserved id stops the program with an error; its first line marks it as generated, and a build refuses to replace a file at that path without the mark. `level` is 0 (stored) to 9 (default 6). The `pack` tool does the same without a build, with `level` overriding every entry's, and reports each entry's images, upload files and characters; `build`, runs and `in_game` runs pack the entries too and upload the files with the assets; a run imports the modules its entries generate from the current PNG files, added and removed ones included, and notes a project module that differs, which `pack` or `build` rewrites. A `code` run without `project` deploys neither assets nor upload files unless `assets: true`.
