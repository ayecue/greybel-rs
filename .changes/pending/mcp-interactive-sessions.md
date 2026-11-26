---
rs/greybel-mcp: minor
rs/greybel-cli: minor
rs/greybel-builder: minor
rs/greybel-bundler: minor
---

`greybel mcp` gains interactive sessions: `session_start` runs a program across several calls as kind `run`, `debug` or `repl`, and `session_input`, `session_wait`, `session_pause`, `session_continue`, `session_step`, `session_evaluate`, `session_breakpoints`, `session_screen` and `session_end` drive it. A session waits when its program requests input, so a line or key can be sent for the prompt; with `prompt_user`, the server prompts the client's user through MCP elicitation. `run` with breakpoints and `session_start` accept `in_game` to debug and explore in Grey Hack. The `greyhack-assistant` skill looks up information about the player's game with read-only queries run in it, with a reference of tested query programs.

Tools that take a program also accept a `project` folder and an `entry` of its `entries`; `build` of a project without `entry` builds every entry. Sessions can form a `group` (`all_entries` starts a project's entries in one), which `session_wait` (with `until_output`), `session_pause` and `session_end` take, and `session_list` lists them. Sessions and runs of one seed share its world. `greybel build` and the MCP `build` write `.greybel-source-maps.json` with each built file's source map (`SourceMapIndex`, `OutputFile::source_map`); imports skip it, and the MCP `source_position` tool translates a line of a built file back to its source.
