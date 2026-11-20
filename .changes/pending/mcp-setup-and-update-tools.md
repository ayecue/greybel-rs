---
rs/greybel-mcp: minor
rs/greybel-cli: minor
rs/greyhack-setup: patch
---

`greybel mcp` has `game_setup_status` (Grey Hack's setup as JSON, changing nothing), `update_check` (whether a newer `greybel` is released) and, with `--allow-game`, `game_setup` (install or remove BepInEx and the message hook, set the port, remove the duplicate Steam library). In-game `run` and `import_into_game` results warn about a message hook of another version.
