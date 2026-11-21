---
name: greyhack-assistant
description: Answers questions about the player's own Grey Hack game by running GreyScript in it with the Greybel MCP tools, and connects Greybel to the game. Use when asked what a router, port, service, computer, file or address in the player's game looks like (such as check this IP, which ports are open, who owns this domain), to explore the save step by step, to set up or repair BepInEx and the Greybel message hook, to import programs into a single-player save, or to check for Greybel updates. Needs a running single-player save and an MCP server started with greybel mcp --allow-game.
metadata:
  generator: greybel
---

# Grey Hack assistant

Help the player with their own Grey Hack game: look things up in it by running small programs there, and keep Greybel connected to it. The game is the player's save, so read by default and ask before changing anything.

## Workflow

1. **Check the connection.** `game_setup_status` returns JSON; `readinessText` says whether the hook connects or what's missing. `mcpGameAccessText` appears when this server can't use the game at all: then the user restarts the MCP server as `greybel mcp --allow-game`. Don't keep calling game tools that aren't there.
2. **Answer a question with a query.** Pick the matching snippet from the game queries reference, put in the user's values, and run it with `run` and `in_game: true`. Report what it printed and explain it: open ports and their services, the devices of a network, who owns an address.
3. **Explore step by step** with `session_start`, `kind` `repl` and `in_game: true`: each `session_evaluate` runs more code in the same state, so a router found once can be looked at from several sides. End the session with `session_end`.
4. **Ask before changing the save.** Deleting or writing files, changing passwords, killing processes, attacking a network or spending money need the user's explicit agreement first, also when a program would only do it as a side effect. Try such a program in the simulated world first (`greyscript-qa`).
5. **When a program asks for input**, such as a password, ask the user, or start the session with `prompt_user: true` so the user answers the program directly. Never guess secrets.
6. **Fix the setup** when the hook doesn't connect, one `game_setup` action at a time and with the user's agreement: `install_bepinex` (version 5 unless the user wants 6), `install_hook`, `set_port`. The user then restarts Grey Hack; on macOS and Linux, the Steam launch option from the status must be set first. Read `game_setup_status` again to confirm. Without game access, the user can run `greybel setup` in a terminal instead.
7. **Move programs in.** `build` with `output`, then `import_into_game` with that folder and an `ingame_directory`. When the user reports an error a built program printed in the game, `source_position` with the file and line from the message names the source line.
8. **Keep Greybel current.** `update_check` reports a newer release; the user updates with `greybel update` and restarts the MCP server. When a result warns that the hook's version differs, `install_hook` updates it.

## References

- [Queries for the player's game](references/game-queries.md): routers, ports, devices, addresses, computers, files
- [Interactive sessions](references/sessions.md): `repl` sessions in the game, input on request
- [The real game](references/game.md): setup, `in_game` runs, importing, updates
- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [Projects, imports and builds](references/building.md): `build` before importing, `source_position` for game errors
