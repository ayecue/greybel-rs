# Greybel CLI

The `greybel` command builds and transforms GreyScript, runs and debugs programs in a simulated Grey Hack world or in the game, imports files, and provides a REPL, web editor launcher, and MCP server.

For editor features, see [VS Code](vscode.md). Commands that access Grey Hack require the message hook; see [Grey Hack integration](greyhack-integration.md). Local builds, mock execution, and the REPL do not need the game or plugin.

## Installation

Download a platform binary from [GitHub Releases](https://github.com/ayecue/greybel-rs/releases) and put `greybel` on your `PATH`.

Alternatively, from the root of a `greybel-rs` checkout with Rust installed:

```sh
cargo install --path apps/rs/greybel-cli --locked
```

Choose the release artifact for your operating system and architecture. The source installation uses the checkout's locked dependencies.

```sh
greybel --help
greybel build --help
```

Running `greybel` without a subcommand also prints its command list.

### Updates

`greybel update` replaces `greybel` and its companion programs with the newest release for its platform, after checking the download's SHA-256; `greybel update --check` only reports whether there is one. Releases come from `https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel/` (`GREYBEL_UPDATE_URL` names another location). When the program folder isn't writable, the message names the archive to download instead.

In a terminal, commands print one line after their output when a newer version is available. They check at most once a day, on a thread of their own, so no command waits for it; `mcp`, `update`, `world` and `daemon` don't, and `GREYBEL_NO_UPDATE_CHECK=1` turns it off.

### Grey Hack setup

`greybel setup` installs BepInEx, the message hook and its port in Grey Hack, as described in [Grey Hack integration](greyhack-integration.md#set-up).

## Projects and profiles

All settings are optional. When a command names a file, Greybel looks for the nearest `greybel.json` in that file's folder or a parent folder. Without a file argument, discovery starts in the current folder. Without a configuration file, defaults apply and paths are relative to the current folder.

`greybel init [FOLDER]` creates the folder's `greybel.json` (the current folder by default, created when missing). It holds the entry and the default seed; other settings keep their defaults. `--entry FILE` names an entry, relative to the folder, and can be repeated; without one, `main.src` (or `main.gs`, `main.ms`) or the folder's only GreyScript file is the entry, and with neither `entries` stays empty. An existing `greybel.json` stays unless `--force` is given.

A typical project is:

```json
{
  "entries": ["src/main.src"],
  "extensions": ["src", "gs", "ms"],
  "strictMode": false,
  "format": {
    "indentation": "Whitespace",
    "indentationSpaces": 2,
    "retainParentheses": false
  },
  "build": {
    "output": "build",
    "mode": "Uglify",
    "obfuscation": false,
    "ingameDirectory": "/root/",
    "autoCompile": true,
    "installer": {
      "active": true,
      "maxChars": 160000,
      "allowImport": false
    },
    "split": { "active": false, "maxChars": 160000 },
    "assets": { "files": [], "exclude": [], "ingameFolder": "assets" },
    "deploy": { "allowImport": false },
    "variables": { "files": [".env"], "values": {} }
  },
  "run": {
    "seed": "test",
    "params": [],
    "programName": "myprogram",
    "memoryLimit": 1024,
    "variables": { "files": [".env"], "values": {} }
  }
}
```

`entries` supplies the files for `greybel build` and the first entry for `greybel execute` when no file is named. Entry and environment-file paths are relative to the project folder. `extensions` lists suffixes an import may omit, in lookup order; its default is `src`, `gs`, `ms`. `strictMode` rejects Greybel syntax that Grey Hack's compiler does not accept. `exclude` is a separate type-analyzer exclusion glob, defaulting to `**/{node_modules,.*}/**`; it does not exclude build dependencies.

Build settings also include `outputName` for a single entry, `disableLiteralsOptimization`, `disableNamespacesOptimization`, `excludedNamespaces`, and `multilineStrings`. `multilineStrings` sets how builds and runs write strings with line breaks: `Replace` (default) writes `"a¶b".replace("¶",char(10))` with a marker character the string doesn't contain, which keeps the file about the size of the source and takes one pass at run time; `Concatenation` writes `"a"+__NL+"b"` with `__NL=char(10)`; `Join` writes `__MSTR(["a","b"])`. Grey Hack saves at most 160,000 characters per file, so the other two styles can make an imported file with a long string too large for the game. `memoryLimit` is in MiB and applies to mock execution. `run.lineLimits` (`{ "textPerLine": 256, "tagsPerLine": null }`) replaces the game's rule for cutting long printed lines with the one of the greyhack-customizable-output mod: a line whose visible text is longer than `textPerLine` characters, or whose tags take more than `tagsPerLine` characters, is cut into pieces of `textPerLine` characters; `null` for `tagsPerLine` means no tag limit. `greybel execute` and `greybel repl` take `--text-per-line N` and `--tags-per-line N` for the same. Unknown configuration fields are rejected. The complete format is the typedef schema [schemas/greybel/model.schema](../schemas/greybel/model.schema); the Rust and TypeScript readers of `greybel.json` are generated from it. Unknown diagnostic codes and syntax feature names are rejected too.

Profiles override `build` and `run`:

```json
{
  "build": { "installer": { "active": false } },
  "profiles": {
    "release": {
      "build": { "mode": "Uglify", "obfuscation": true }
    },
    "ingame": {
      "extends": "release",
      "build": { "ingameDirectory": "/home/user/" }
    }
  }
}
```

Objects merge key by key; arrays and scalar values replace the inherited value. `extends` applies another profile first. Select a profile with `--profile NAME` or the `GREYBEL_PROFILE` environment variable. Explicit command options override the selected project's corresponding settings.

## Build and transform

```sh
greybel build src/main.src
greybel build "src/*.src" dist --uglify
greybel build --profile release
greybel build src/main.src --output-filename app.src
```

The first argument is a file or glob; quote globs so Greybel, rather than the shell, expands them. With no file, every configured entry is built. `--output-filename` (`build.outputName`) is valid only for a single entry.

By default, output goes under `build/` in the project folder. A positional output folder is a base folder, so `greybel build src/main.src dist` writes to `dist/build/` unless `build.output` says otherwise. `--disable-build-folder` writes directly into the base folder. Unless that option is used, Greybel removes the previous configured build-output folder before writing; use a dedicated output folder. The output folder also gets `.greybel-source-maps.json`, the source map of each built file (typedef schema [schemas/greybel-build/model.schema](../schemas/greybel-build/model.schema)); the MCP `source_position` tool reads it to translate a line the game reports in a built file back to its source, and importing a build into the game leaves it out.

Set `build.split.active` to `true` to split output longer than `build.split.maxChars` (160,000 by default, minimum 1,000). An oversized `main.src` becomes `main.1.src`, `main.2.src`, and so on beside it, with ordered absolute `import_code` lines in `main.src`. Cuts occur only at line breaks, and expanding the imports reproduces the bundled text exactly. Existing entry-level `import_code` calls stay separate; an oversized file they name is also split. Every part has its own source-map slice. Builds reject a line longer than `maxChars`, more than 4,000,000 characters after expansion, and an oversized import below entry level because Grey Hack expands only one import level. Auto-compilation and deployment handle parts like other source files.

`build.assets` lists data files the program reads at run time, such as maps or pictures encoded as text, so they stay out of the scripts' 160,000 characters. `files` and `exclude` are glob patterns relative to the project folder; each pattern in `files` must match a file, and each asset must be text of at most 160,000 characters. `ingameFolder` (`assets` by default) is relative to `ingameDirectory` or absolute, and each asset retains its project-relative path within it. Builds copy the assets into the output folder and the installer and import them with `--create-ingame`; `greybel execute`, VS Code, the web editor and the MCP write them into the simulated world, or onto the player's computer for in-game runs, before each launch. Auto-compilation doesn't remove them. Each asset folder contains `.greybel-assets`, Greybel's record of the assets it wrote: one `<md5> <path>` line per asset. A launch or in-game build compares each asset's MD5 with the file in the game, writes only the missing or different ones (so an asset edited in the game is written again), deletes the assets the record lists that the project no longer has (never other files), and reports `Assets: 3 written, 114 unchanged, 1 deleted.` This works in multiplayer too: Greybel's deploy script does the writing on the server as a program the player runs. Programs read them through `#envar ASSET_FOLDER`, the asset folder with a trailing `/`, unless the project defines that variable itself:

```greyscript
map = get_shell.host_computer.File(#envar ASSET_FOLDER + "maps/e1m1.txt").get_content
```

`build.assets.bundle` (`{ "module": "src/assets.src" }`, default module `assets-bundle.src`) joins the assets into files of at most 160,000 characters, filled in the order of their paths (an asset is never split), named `.greybel-bundle.1`, `.greybel-bundle.2` and so on in the asset folder. A deploy then checks and writes a few large files instead of many small ones: fewer round trips and fewer of Grey Hack's file system saves. Before transpiling, builds and launches generate `module`: it exports `FILES` (the bundle files' in-game paths), `TABLE` (each asset's bundle file, offset and length) and `read(path)`, which returns the content of the asset at `path`, relative to the asset folder, or `null`. It needs neither the message hook nor the terminal extension. Its first line marks it as generated; a build refuses to replace a file at that path without the mark.

```greyscript
#import assets from "assets.src"
map = assets.read("maps/e1m1.txt")
```

Simulated runs start as a normal user by default, who can't read `/root`; use an `ingameFolder` in the user's home, such as `/home/test/assets`, or `run.user: "Root"`.

`build.pack` turns PNG images into upload files for `greybel.upload` (see the `greybel-libraries` guide chapter):

```json
"pack": [
  { "files": ["art/walls/*.png"], "palette": "art/palette.txt", "output": "walls.pak",
    "module": "src/art/walls.src", "firstImage": 100, "level": 9 }
]
```

Images get ids from `firstImage` in sorted path order. `palette` is a text file of `RRGGBB` or `RRGGBBAA` colors separated by spaces or line breaks, the first being index 0; a fully transparent pixel maps to the color with alpha `00`, and a color missing from the palette is an error naming the file and pixel. `level` is the DEFLATE level, 0 (stored) to 9 (default 6). Builds write the upload files next to the assets, at most 160,000 characters each (`walls.pak`, `walls.2.pak` and so on), and, before transpiling, `module`: a GreyScript file exporting `FILES` (the files' in-game paths) and `IMAGES` (each PNG path's image as `gfx.Image.reserve(id, width, height)` of `greybel:canvas`), and, when the entry lists `lightTables` patterns, `LIGHT_TABLES` (each light table as `gfx.LightTable.reserve(id, levels)`). A light table is a text file of one row of palette indices per light level, separated by spaces, or a PNG image as wide as the palette with one row per level whose colors are looked up in `palette`; ids follow the sorted paths from `firstLightTable` (default 1), and a build refuses entries whose light table ids overlap. A build refuses entries whose image ids overlap. Its first line marks it as generated; a build refuses to replace a file at that path without the mark. Launches upload the files with the assets. `greybel pack [output] [--level N]` packs the entries without a build: it writes the upload files below their in-game asset path in `output` (default `build.output`) and rewrites the modules.

There is no separate `greybel transform` subcommand. A build transforms each file **and resolves its dependencies**. Standalone transformation without resolving `#include`, `#import`, or `import_code` is available as the editor's transform operation and the MCP `transform` tool.

### Output modes

| Mode | Selection | Output |
|---|---|---|
| `Default` | `build.mode: "Default"` | Source as written, without comments; no special optimization or formatting. |
| `Uglify` | `--uglify` / `-u` | Minified code with literal and namespace optimizations. |
| `Beautify` | `--beautify` / `-b` | Formatted code using the `format` settings. |

Uglify builds support `--obfuscation` / `-o` to shorten names even where code reads them as strings, `--disable-literals-optimization`, `--disable-namespaces-optimization`, and `--exclude-namespaces NAME...` to preserve selected names. The namespaces optimization also calls general API functions through short global aliases (`globals.A=@get_shell`, then `A()`) when that makes the build shorter; a function the program assigns, takes as a parameter or writes through `globals` keeps its name, and a write through `globals`, `locals` or `outer` with a computed key turns the aliases off. `--multiline-strings concatenation|join` overrides `multilineStrings`. Beautify builds support `--beautify-keep-parentheses`, `--beautify-indentation tab|whitespace`, and `--beautify-indentation-spaces N`.

Use `--strict-mode` to reject syntax extensions and `--file-extensions EXT...` to replace the import suffix list. `--silent` suppresses build progress, not errors.

## Source imports and directives

Greybel supports three different dependency mechanisms:

```greyscript
#include "lib/constants.src"
#import math from "lib/math.src"
import_code("lib/runtime.src")
```

- **`#include "path"`** inserts the file at that location. Included code shares the including file's scope and is included each time the directive appears. `#include type "path"` is a type-only include: it emits no runtime code, and the language server only reads the file's type declarations (`@vtype`, `@type`, `@property`, `@function`), not its variables.
- **`#import name from "path"`** evaluates a module once, caches it, and binds `name` to its `module.exports` map. Later imports reuse the cached module.
- **`import_code("path")`** keeps code in separate built files for Grey Hack's compiler. It does not return a `module.exports` object. Greybel supports relative and nested imports, rewrites paths for their in-game locations, and moves nested imports into the entry file where the game requires it. Keep `import_code` at the head of a file; nested import locations cannot otherwise be guaranteed.

Relative paths start at the importing file. For `import_code`, an absolute path starts at the project folder, or the entry file's folder without a project. Builds include all three dependency kinds; standalone transforms process only the supplied source and do not load those dependencies.

Other compile-time directives are:

```greyscript
name = #envar NAME
text = #inject "data.txt"
print #line
print #filename

#if DEBUG
print "debug"
#else
print "release"
#endif
```

`#envar` produces a string or `null` when unset. Editors and the MCP `check` analyse with the project's build values, so they show `#envar` values on hover, fade the branch of `#if` the values exclude, and report names the project doesn't set. `#if` selects source at compile time: unset, empty, `0`, and `false` values are false; other values are true. `#inject` inserts a file's contents as a string literal, while `#line` and `#filename` identify the directive's source location.

### Syntax extensions

Compound assignments `+=`, `-=`, `*=`, `/=`, `%=`, and `^=` are supported generally; strict mode accepts them for current GreyScript and MiniScript 1.6.2 or later. List and map literals may also have trailing commas in both modes.

Outside strict mode, the parser and transpiler additionally support:

- `/* ... */` block comments;
- bitwise operators `|`, `&`, `<<`, `>>`, and `>>>` (`^` remains exponentiation);
- single-line `for` and `while` bodies;
- trailing commas in call argument lists;
- multiline string literals, which builds convert to Grey Hack-compatible code;
- parameter defaults that aren't literals, such as `function(items = [], count = items.len)`. The default is evaluated in the function on each call that omits the argument or passes `null`; builds write it as `if @items == null then items = []` at the start of the function;
- the `debugger` statement;
- string templates, `let`/`const`, `enum`, spread and map shorthand, destructuring, loop indexes, short functions, `switch`, ternary expressions, `??` and optional chains, `assert`, `export` and named imports, classes, and types in code.

The guide chapter [Syntax features](../greybel/ts/greybel-api-reference-web/guide/chapters/syntax-features.md) describes each of them with examples and what builds write for them. It is also shown in the GreyScript API reference (the `Greybel: API documentation` command in VS Code).

```greyscript
/* Greybel extensions are transformed by a build. */
total = 0
for n in range(1, 3) total += n
flags = 6 | 3
items = [1, 2,]
```

Enable `strictMode` or `--strict-mode` when source must be accepted directly by Grey Hack without a Greybel build.

To turn off single syntax features instead, list them under `syntax` in `greybel.json`, for example `"syntax": { "ternary": false, "classes": false }`. A feature not listed is on; the names are listed in the guide chapter. Builds, runs, the language server and the MCP check tool use the setting.

### Environment values

Builds read `build.variables`; runs and the REPL read `run.variables`. Both default to reading `.env` in the project folder. Files contain one `NAME=value` per line, with blank lines and lines beginning with `#` ignored. Missing configured files contribute no values.

```sh
greybel build src/main.src --env-files .env.local --env-vars DEBUG=1 NAME=Ada
greybel execute src/main.src --env-vars DEBUG=1
```

Values are applied in this order, with later values winning:

1. `variables.files`, in listed order;
2. `variables.values` from `greybel.json`;
3. `--env-files`, in command-line order;
4. `--env-vars` assignments.

These directives read Greybel's configured values, not arbitrary process environment variables. Do not put secrets into values that will be embedded in distributed source.

## Installers and in-game builds

Installer generation and auto-compilation are enabled by default. A build writes `installer0.src`, `installer1.src`, and so on as needed. These scripts recreate all built files in the game and are split at `build.installer.maxChars` (160,000 by default).

```sh
greybel build src/main.src --no-installer
greybel build src/main.src --installer --max-chars 160000 --no-auto-compile
greybel build src/main.src --create-ingame --ingame-directory /root/myapp/
```

`--auto-compile` compiles an installed or deployed build and deletes its source files after compilation; `--no-auto-compile` leaves those sources in place. `--allow-import` enables `allowImport` for auto-compiled installers and deployments when the compiled program needs to import code. `--no-installer` affects generated installer files, not deployment.

`--create-ingame` additionally deploys the build into the game with the message hook on port 7777 by default; `--port` selects another port. Local output is still written. With auto-compile enabled, deployed sources are deleted after compilation. The deploy runs as one program in a terminal the hook opens: the progress (assets checked, each file written, each compiled program) shows as it happens and ends with a line such as `Deployed into Grey Hack: 3 written, 22 unchanged, 1 deleted, 1 compiled`. See [Grey Hack integration](greyhack-integration.md) before using game deployment.

## Execute and debug

```sh
greybel execute src/main.src
greybel execute src/main.src --seed demo --params alpha beta
greybel execute src/main.src --interactive
greybel execute src/main.src --debug --break src/main.src:12
greybel execute src/main.src --env-type in-game
greybel execute src/main.src --screenshot terminal.png --window-width 1000 --window-height 600
```

With no file, the first project entry runs. `--params` / `-p` supplies the program's `params`; `--interactive` / `-i` instead prompts for one whitespace-separated line of parameters. `--program-name` changes the default `myprogram` binary name.

`--screenshot FILE` saves the terminal window at the end of the run as a PNG, drawn with Grey Hack's fonts, colors and TextMesh Pro rendering; `--window-width` and `--window-height` set the window, 1000 × 600 pixels by default, which shows the end of the output. With `--env-type in-game`, Grey Hack draws an off-screen mirror of the program terminal with the player's theme, and the result says `drawn by Grey Hack`. An older hook or a game without a graphics device selects the simulator image instead, with the reason in stderr. When a program prints more than 160,000 characters between two terminal updates, Grey Hack discards the oldest of them; simulated runs then print a warning with the number discarded.

`--stream [PORT]` streams the terminal live over HTTP on 127.0.0.1 while the program runs, one frame per terminal update, and prints the address: a page at `/` for a browser, Motion JPEG at `/stream.mjpeg` (browsers, VLC, OBS), YUV4MPEG2 at 10 frames per second at `/stream.y4m` (VLC, ffmpeg) and the latest frame at `/frame.png`. In-game streams use frames drawn by Grey Hack by default and report a simulator fallback with its reason. Without a port it takes a free one. ffmpeg records the stream in any format, for example `ffmpeg -i http://127.0.0.1:PORT/stream.y4m game.mp4`. The streams end when the program ends.

### Mock and shared worlds

The default `--env-type mock` generates a local simulated Grey Hack world. `--seed` / `-s` changes the default `test` seed; the same seed generates the same world. The mock world approximates Grey Hack; use an in-game run when exact game behavior matters. The local root shell is available as `get_shell("root", "test")`. Programs run as the player's user `test`; `--user root` or `run.user: "Root"` in `greybel.json` runs them as `root`, as after `sudo -s` in the game.

`execute`, `repl` and `mcp` run programs in the world server of their seed that the machine's daemon runs, which the commands and VS Code windows of the machine share (see [Daemon and tasks](#daemon-and-tasks)). The command starts the daemon (`greybel-daemon`, beside `greybel`) when none runs on port 41741 of `127.0.0.1`. The daemon starts the program's runtime (`greybel-runtime`) and one world server per seed (`greyhack-world-server`) when a program first asks for it; a world server shuts down after 600 seconds without connections, and the daemon starts it again for the next program.

| Option | Effect |
|---|---|
| `--daemon-port PORT` | Uses the daemon on another port. The `GREYBEL_DAEMON_PORT` environment variable does the same. |
| `--daemon-idle-timeout SECONDS` | Sets how long a daemon the command starts stays up without connections and tasks; `0` keeps it running. The `GREYBEL_DAEMON_IDLE_TIMEOUT` environment variable does the same. |
| `--daemon-auto-update` | Updates a daemon older than this `greybel` to the newest compatible release when the command connects to it, unless runs or builds use it. The `GREYBEL_DAEMON_AUTO_UPDATE` environment variable does the same. |
| `--world-idle-timeout SECONDS` | Sets how long a world server started for the command stays up without connections; `0` keeps it running. |
| `--own-world` | Runs each program in a world server of its own, which the daemon keeps in memory and stops when the program ends. The `GREYBEL_OWN_WORLD` environment variable does the same. |
| `--world ADDRESS` | Uses the world server at `ADDRESS` instead. |
| `--worlds FOLDER` | Sets the folder in which a world server started for the command saves its worlds. The `GREYBEL_WORLDS` environment variable does the same. |

World servers save the world of each seed, so it continues where it stopped when a server starts again. The worlds are kept in `greybel/worlds` in the user's data folder (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` elsewhere), listed by seed in its `worlds.json`. While one server uses a seed's saved world, a second server of the same seed runs its world in memory only.

`worlds.json` records the database layout of each saved world: the schema version of each part of the world and a hash of its tables. A world saved by an older Greybel version is migrated when its parts have newer versions with migrations. A world whose tables changed without a version step is renamed with an `.outdated` suffix and generated again, as is a world that fails to load (`.unreadable`). A world saved by a newer Greybel version is not changed; the server runs a world in memory instead.

```sh
greybel world list                   # saved worlds, with size, last use, database file and running servers
greybel world list --json            # the saved worlds as a JSON array
greybel world delete --seed old      # delete a saved world whose server isn't running
greybel world delete --seed old --stop  # stop its server first, interrupting programs running in it
greybel world reset --seed test     # generate the seed's world again; running programs are interrupted
greybel world locate --seed test    # the address of the seed's world server, which the daemon starts if absent
greyhack-world-server --seed test   # serve a world yourself; see --help for --port, --idle-timeout, --memory
```

World administration runs as daemon tasks of `greyhack-world-server worlds list` and `worlds delete`; clients don't open the databases themselves. Deleting a running world without `--stop` fails. The JSON array contains `seed`, `file`, `size` in bytes (a string, as JSON has no precise 64-bit integer), `created`, `lastUsed` (Unix seconds), and `isReadable`, which is true when the database exists with the current format. Its shape is defined by [`schemas/world-list`](../schemas/world-list/model.schema).

A run compiles the program and its dependencies into a binary in its user's home folder, normally `~/myprogram`, so `program_path` and `launch(program_path)` work. In the game this binary exists only for the run.

### In-game execution

`--env-type in-game` (alias `ingame`) runs in Grey Hack through the message hook; `--port` changes its default port 7777. Execution and debugging in the game require **single-player**. The message hook is not needed for mock runs.

### Terminal debugger

`--debug` / `-d` stops at `debugger` statements and breakpoints. Each `--break FILE:LINE` adds a breakpoint and implies debug mode. At a stop, enter `help` for commands. Common commands are `continue`, `next`, `step`, `out`, `stack`, `vars`, and `terminate`; any other input is evaluated as code in the current frame.

## Daemon and tasks

`greybel-daemon` runs the daemon of the machine on port 41741 of `127.0.0.1` (`--port PORT`); commands, the MCP server and VS Code start it themselves when they need it, and ask it for every runtime, builder and world server they use. It writes a token to `greybel/daemon/<port>.token` in the user's data folder, which only the user can read, and accepts only connections that open with it, so other users of the machine can't make it start programs. It starts programs of its program folder, greybel's own folder by default (`--programs FOLDER`), as tasks, each in a process group of its own (a job object on Windows), so stopping a task ends the processes its program started; records their progress, state, output, log and exit; passes the protocol of a task's program to the app that controls the task; and ends a task when that app disconnects, unless the task is detached. It stops after 600 seconds without connections and running tasks (`--idle-timeout SECONDS`, `0` keeps it running).

A task can name a version of greybel to run its program from. The daemon then starts the program of that version in `greybel/toolchains` of the user's data folder (`--toolchains FOLDER`, `GREYBEL_TOOLCHAINS`), uses the newest installed version that meets the task's requirement instead, or installs the version from the release feed, checking its SHA-256. Versions without a use for 30 days are removed, except the newest, the daemon's own and those of running tasks. A version, as greybel's release archive, contains `greybel` and the programs the daemon starts for it and for editors: `greybel-daemon`, `greybel-runtime`, `greybel-builder`, `greyhack-world-server` and `greybel-lsp`. `greybel update` replaces all of them; when one can't be replaced, it restores the previous ones.

`greybel toolchain` manages the versions through the daemon of `--daemon-port`, starting it when none runs. `remove` refuses a version a running task's program or the daemon itself is from.

```sh
greybel ps               # running tasks; --all also lists the 50 most recent ended ones
greybel stop 3           # end task 3 and the programs it started
greybel daemon stop      # end every task and stop the daemon
greybel daemon update    # replace the daemon with the newest release's (--version V for another, --force to stop running tasks)
```

A daemon of another version than a command refuses its connection with the versions of both, for example *"The Greybel daemon on port 41741 (greybel 1.0.0): The provider is at version 1.0 which does not satisfy the client requirement of 2.x. Please update the provider."* `greybel daemon update` replaces an older daemon on the same port with the daemon of the newest release, which it installs in `greybel/toolchains`; `--daemon-auto-update` makes commands do the same. An update stops world servers, which save their worlds, and refuses while runs, builds or debug sessions use the daemon unless `--force` stops them. Daemons from this release on accept these requests whatever their version, so any later `greybel` can update or stop them.

```sh
greybel toolchain list                         # installed versions, newest first
greybel toolchain install 0.4.1                # or `latest`
greybel toolchain path 0.4.0 --requirement ^0.4  # program of 0.4.0, or the newest installed 0.4.x
greybel toolchain remove 0.4.1
```

The daemon is the only program that writes the store: all four commands go through it, and `path` looks the version up without installing it. A version installed another way gets a record of its use the first time the daemon starts a program from it.

## Import files without building

```sh
greybel import scripts
greybel import src/main.src --ingame-directory /root/myapp/ --port 7777
```

`greybel import TARGET` uploads a file or a folder of files unchanged through the message hook. It does not transpile, bundle, or auto-compile them. The destination defaults to the project's `build.ingameDirectory` (`/root/` by default), and `--profile` is honored. Use `--silent` to suppress the completion message. See [Grey Hack integration](greyhack-integration.md) for setup.

## REPL

```sh
greybel repl
greybel repl --seed demo --profile development
```

The REPL evaluates GreyScript in one persistent mock program, retaining variables and functions between entries. Non-`null` expression results are printed. Incomplete blocks continue on following lines; an empty line submits accumulated multiline input. Relative imports resolve from the current directory, and the project's run variables and source settings apply.

Enter `exit` or send end-of-input to quit. Evaluation errors are reported without discarding the session. The standalone REPL runs only in the mock world.

## Web editor

```sh
greybel ui
greybel ui --url https://editor.greyscript.org
```

This opens the web editor in the system browser; it does not start a local web server. The default URL is `https://editor.greyscript.org`.

## MCP server

Configure an MCP client to launch this as a **stdio** server:

```sh
greybel mcp
```

When a client does not expose the tools, call one directly without an MCP client:

```sh
greybel mcp call run '{"code":"print(\"hi\")","screenshot":true}'
greybel mcp call run @arguments.json --image-folder screenshots
greybel mcp --daemon-port 41858 --worlds ./worlds call api_search '{"query":"print"}'
```

The arguments can be a JSON object, a JSON file path, or `@FILE`. Direct calls accept the server's `--daemon-port`, `--worlds`, `--allow-game`, and message-hook options, print text results, and exit non-zero when the tool reports an error. Image results are listed by default; `--image-folder FOLDER` decodes and saves them as numbered files.

The server exposes `api_search`, `api_reference`, `guide_search`, `guide_read`, `check`, `quick_fixes`, `apply_fix`, `transform`, `build`, `run`, `run_tests`, the `session_*` tools, and `world`. These tools use `greybel.json` where applicable, and build, transform, and run requests can select a project profile. Tools that take a program accept GreyScript in `code`, a file in `path`, or a `project` folder with `entry` naming one of its `entries` (optional when there is one), exactly one of them; `build` with a `project` and no `entry` builds every entry. An empty or blank optional text field, such as `"path": ""` or `"profile": ""`, counts as absent, since clients and models often send those for fields they don't use. `build` warns about output files longer than the 160,000 characters Grey Hack saves per file. `source_position` translates a line of a built file, given by its output-folder or in-game path, back to the source file and line.

`run` returns the final terminal as plain text and notes rich-text tags Grey Hack would show as text (such as `<colr=red>`) or change (a `<size>` above 60). With `report: "summary"` it adds counts and layout notes: wrapping, text past the window's edges, glyphs drawn over others, long lines Grey Hack splits, and lines scrolled out of view; `"styles"` also lists each line's styles (colors, sizes, sprites, positions and layout tags), and `"geometry"` and `"lines"` add per-line tables. With `screenshot` it adds a PNG of the terminal window at the end of the run. Simulated runs draw it in software with Grey Hack's fonts, colors and TextMesh Pro rendering, as the VS Code and web terminals draw it. In-game runs and sessions use images drawn by Grey Hack by default, with the player's theme; an older hook or missing graphics device produces a simulator image and a note with the reason. `frames`, `performance` and session streams use the same game images when available. `window_width` and `window_height` set the window, 1000 × 600 pixels by default; the window shows the end of the output. An in-game report with Grey Hack's screenshot uses the size of the game's terminal instead. `region: {x, y, width, height}` crops screenshots and saved frames in window pixels, and `scale` resizes them from 0.1 to 16, repeating pixels above 1 and averaging them below 1; `session_screen` shares both options. Simulated runs also note when Grey Hack's output limit discarded output: it sends at most 160,000 characters between two terminal updates.

`run` and `run_tests` take `keys` for `poll_input` and any-key `user_input`: key names as `poll_input` returns them (`w`, `UpArrow`, `Space`), each pressed at an optional `at_seconds` after the program starts and remaining down for an optional `duration_seconds`. As in Grey Hack, a poll returns the last key pressed since the previous poll, else the key still down. `run_tests` runs a program once per case, with the case's `params` and input, and checks its terminal text (`expected_output`, `contains`, `excludes`) and exit (`completion`, `crash` or `any`). `run` with `programs` starts from 2 to 8 programs, each with its own `params`, input, keys and an optional start delay, in one simulated world, so they see each other's files and services. `run` with `breakpoints` (with optional `condition` and `hit_condition`), `watch` or `max_stops` also stops at `debugger` statements and reports each stop's call stack, variables and `watch` expressions, then continues; `locals: false` omits the variables; sessions list them at `debug` stops and omit them from paused `run` sessions unless `locals: true`. `performance` adds frame and function timing, `function_limit` chooses its function-table size (0 means all), and `per_frame: true` retains only functions called after the first frame. `world` with the default `action: "inspect"` describes the simulated world of a seed: the player's computer and the networks generated so far, a network's router, firewall, ports, services and devices (`ip`), or a computer's users, ports, processes and files (`ip` and `lan_ip`). `action: "list"` lists saved worlds and running servers. `action: "delete"` deletes `seed`; it refuses a running server unless `stop: true`, which interrupts its programs. `guide_search` and `guide_read` search and read the scripting guide of the API reference. `quick_fixes` lists the analyzer's fixes for a file or line and `apply_fix` applies one by its number.

Sessions run a program across several calls, so its input can be given as it asks for it. `session_start` takes `kind` `run` (the default), `debug` (also stops at `breakpoints` and `debugger` statements) or `repl` (runs the code to its end and stops there), and returns the session's state: running, waiting for a line or key after a prompt, stopped with the location, calls, variables and `watch` values, or ended with the terminal. `session_input` answers a waiting `user_input` with a `line` or `key`, or queues it for the next read or `poll_input`; `session_wait` lets the program run on; `session_pause`, `session_step` (`over`, `into`, `out`) and `session_continue` control a debug session; `session_evaluate` runs code where the program is stopped and returns a final expression's value; `session_breakpoints` replaces the breakpoints; `session_screen` returns the terminal with `report` and `screenshot`; `session_end` terminates the program. Each call returns after `wait_seconds` (3 by default) unless the program stops, waits or ends first, with the output printed since the previous call. With `prompt_user`, the server asks the client's user for the program's input through MCP elicitation when the client supports it. Sessions and runs of one seed share its world, so programs running at the same time see each other's files and services. `group` on `session_start` names a group of sessions, and `all_entries` with a `project` starts each of its entries in one group named after the project folder; `session_wait`, `session_pause` and `session_end` accept `group`, `session_wait` with `until_output` waits until a session prints a text, such as a server's ready message, and `session_list` lists the sessions with their kind, group, program and state. Up to 8 sessions run at once, and a session no call reaches for 10 minutes ends.

`session_start` takes `in_game` like `run`, to debug or explore in the game's own interpreter.

For navigating a project's code it also exposes `document_symbols`, `find_symbol`, `find_references`, `describe`, `call_hierarchy`, and `rename`. They analyse every script of the project (the folder of the nearest `greybel.json`, else the given folder) except the build output folder, as the language server does. Symbols are addressed by name path, such as `App.utils.format`, `main.count` for a local of `main`, or `game.shoot` for `shoot` exported by the file `#import game from "game.src"` imports, or by `path`, `line`, and `column`; an ambiguous name returns the matching name paths. `rename` writes the changed files unless `dry_run` is set. The server uses its process working directory for standalone code and relative paths.

`game_setup_status` reports Grey Hack's setup as `greybel setup status --json` does, changing nothing: BepInEx, the message hook and its version, the port, whether the hook connects, and the Steam launch option. `update_check` reports whether a newer `greybel` is released; the agent then asks to run `greybel update` and restart the server, as the server can't replace itself while it runs.

Game access is disabled by default. To permit in-game `run` and session requests and add the `import_into_game` and `game_setup` tools, start it with:

```sh
greybel mcp --allow-game --port 7777
```

`game_setup` makes one change per call: `install_bepinex` (with `bepinex` 5 or 6), `remove_bepinex`, `install_hook`, `remove_hook`, `set_port` (with `port`) or `remove_duplicate_steam_api`, optionally for the game folder `game`, and returns the new status. Only enable `--allow-game` for a client that should be allowed to execute programs, import files and change the setup of Grey Hack. In-game MCP execution also requires single-player and the message hook. A message hook of another version than this Greybel's adds a warning to `run` and `import_into_game` results.

### Skills

The server bundles six [Agent Skills](https://agentskills.io) that show an agent which tools to use for a task, in which order, and the pitfalls of each:

| Skill | For |
|---|---|
| `greyscript-coder` | Writing and changing code: API and guide lookups, `check` and quick fixes, trying code |
| `greyscript-reviewer` | Reviewing code without changing it: diagnostics, navigation, verifying API use |
| `greyscript-qa` | Testing and debugging in the simulated world: `run_tests`, `run` with `programs` or `breakpoints`, sessions, `keys`, rich-text output |
| `greyscript-architect` | Project structure: `greybel.json`, the import forms, multi-program designs, refactoring, builds |
| `greyhack-assistant` | Answering questions about the player's game by running read-only queries in it, setting it up and importing into it |
| `greyhack-qa` | Testing in the real game and comparing it with the simulation |

Clients that support the MCP Skills extension list them through `skills/list`; every client can read them as `skill://<name>/SKILL.md` resources. For agents that read skills from a folder, write them with:

```sh
greybel skill install            # .agents/skills of the current folder
greybel skill install --global   # ~/.agents/skills, for every project
greybel skill install --dir FOLDER
```

Each `SKILL.md` records `generator: greybel` in its metadata. Installing again, such as after `greybel update`, replaces those folders; a folder of the same name that greybel didn't write is replaced only with `--force`.
