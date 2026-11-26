---
rs/greybel-mcp: minor
rs/greybel-cli: minor
rs/greybel-builder: minor
rs/greybel-bundler: major
---

`greybel mcp` gains `run_tests` (cases of `params` and input checked against the terminal text and exit), `run` with `programs` (programs sharing one simulated world) and with `breakpoints`, `watch` and `max_stops` (breakpoints with conditions, call stacks, variables and watch expressions at each stop), `world` (the simulated world's player, networks, routers, services, devices and computers), `guide_search`/`guide_read` (the scripting guide) and `quick_fixes`/`apply_fix` (the analyzer's fixes); `build` warns about files longer than Grey Hack saves. `OutputFile::size_violation` (greybel-bundler) says why Grey Hack can't save a built file: its code is longer than `BuildOutput::GAME_FILE_LIMIT` characters, counted in UTF-16 units as the game does. It replaces `BuildOutput::find_oversized_file`, and greybel-builder's build warnings and its check before deploying into the game use it.
