# The real game

Greybel reaches a running Grey Hack through the message hook, a BepInEx plugin installed in the game. Running and debugging programs need single-player; builds and imports also work in multiplayer.

## Setup

1. `game_setup_status` (always available, changes nothing) returns JSON: the game folder, BepInEx, the hook and its version, the port, `readinessText` (whether the hook connects, or what's missing), the Steam launch option macOS and Linux need, and the releases an installation would download. `game` names the game folder when it isn't found through `GREY_HACK_PATH` or the Steam libraries.
2. `game_setup` makes one change per call with `action`: `install_bepinex` (with `bepinex` 5, recommended, or 6), `install_hook`, `set_port` (with `port`; the hook's default is 7777), `remove_bepinex`, `remove_hook` or `remove_duplicate_steam_api`. Downloads are checked against pinned hashes.
3. The user restarts Grey Hack afterwards, and on macOS and Linux sets the Steam launch option the status names. Then `game_setup_status` again: `readinessText` says whether it connects.

Get the user's approval before installing or removing anything: it changes their game folder. `game_setup` exists only on a server started with `greybel mcp --allow-game`; without it, guide the user through `greybel setup` in a terminal instead.

## Running and importing

- `run` with `in_game: true` builds the program and runs it in the game's single-player terminal, with the same `params`, `input` and `keys` as a simulated run (keys reach `poll_input` as a player's keys would: the key's name while it is down, then `""`; `at_poll` is for simulated runs only), and returns its ending and terminal text. The game must be running with a single-player save loaded.
- `window_width` and `window_height` (default 1000 × 600) set the in-game terminal's size: Grey Hack lays the program's output out at that size, `term.size` and `term.text_size` report it after `greybel.init`, and `report` and screenshots show it; `run_tests` takes them for every case or per case. To test at a player's window, pass a size from `game_setup_status`'s `terminalAreaText`, which gives the text area of a new and of a maximised terminal window on the player's screen, such as 640 × 358 and 1793 × 993.
- `run` with `breakpoints` and `session_start` take `in_game: true` as well: breakpoints, stepping and `repl` sessions then work in the game's own interpreter, and a session responds to the game's `user_input` prompts as they arrive.
- `import_into_game` copies a file or folder unchanged into the game's file system under `ingame_directory` (default `/root/`). To put a built program into the game, `build` it with `output` first and import that folder.

Both need `--allow-game`. A result notes when the installed hook's version differs from the one this Greybel targets; running `game_setup` with `install_hook` updates it.

## Updates

`update_check` reports whether a newer Greybel release exists. The user updates with `greybel update` in a terminal and restarts the MCP server; the server can't update itself.
