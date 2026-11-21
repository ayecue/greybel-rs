# Greybel MCP basics

Rules every Greybel MCP tool follows.

## Source: `code`, `path` or `project`

Tools that take a program (`check`, `build`, `run`, `run_tests`, `debug`, `session_start`, each program of `run_programs`) take exactly one of:

- `code`: GreyScript source as text. It runs as the file `code.src` in the folder the MCP server was started in, so its imports resolve from that folder.
- `path`: a file on disk. Its imports resolve from the file, and its project is found from it.
- `project`: a project folder (or its `greybel.json`) with `entry`, one of its `entries` as listed (`src/main.src`) or by file name (`main.src`). `entry` may be left out when the project has one entry; `build` then builds all of them.

```json
{ "project": "/home/me/tools", "entry": "scanner.src" }
```

Leave the others out. An empty or blank optional text field counts as absent, so `"path": ""` next to `code` is fine, but don't put source code into `path`.

`build` takes no `code`; `quick_fixes`, `apply_fix`, `document_symbols` and the game tools take files only.

## Project

A file's project is the folder of the nearest `greybel.json` at or above it; code uses the server's folder. The project supplies the entries, import extensions, build mode, `run.seed`, `run.params`, `run.user`, `#envar` values, diagnostic levels (`diagnostics`), `strictMode` and the `syntax` features that are turned off. A new project is created with `greybel init` in a terminal. Read the `tools` chapter of the guide (`guide_read` with `chapter: "tools"`) for every setting.

- `profile` selects a named profile of `greybel.json`; leave it out for the base settings.
- `variables` overrides `#envar` values, such as `{"MODE": "debug"}`.
- `params` replaces the project's `run.params` for that run.

## Simulated world

`run`, `run_tests`, `run_programs`, `debug`, `session_start` and `world` use a simulated Grey Hack world. The same `seed` gives the same world; the default is the project's `run.seed`, `test`. Worlds persist per seed between runs, so files a program writes stay for the next run with that seed. Programs that run at the same time with one seed, such as sessions or the programs of `run_programs`, share its world and see each other's files and services. `get_shell("root", "test")` is the root shell of the player's computer. `run.user` in `greybel.json` (`"Root"` or `"User"`, the default) sets the user a program runs as.

Runs time out after `timeout_seconds`: 10 by default, at most 120.

## Game tools

`import_into_game`, `game_setup` and `run` with `in_game: true` reach the real game. They exist only when the server was started with `greybel mcp --allow-game`; `game_setup_status` says so in `mcpGameAccessText` when they don't. Don't ask the user to enable it unless the task needs the real game.
