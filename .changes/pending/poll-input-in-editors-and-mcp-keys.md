---
duplex/io: minor
rs/greybel-io: minor
rs/greybel-io-web: minor
ts/greybel-io-web: minor
ts/greybel-runtime-web: patch
ts/greybel-editor-web: patch
ts/greybel-vs: patch
rs/greybel-mcp: minor
rs/greyscript-intrinsics: patch
rs/greyscript-meta: patch
rs/greybel-core: patch
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
ts/greybel-api-reference-web: patch
---

`poll_input` receives the keys pressed on the terminal in the web editor and VS Code: io protocol 1.1 adds `PollKey`, which the page answers as Grey Hack's terminal does, with the last key pressed since the previous poll, else the key held down, so a held key repeats on every poll and presses don't stack up. `poll_input` returns `Enter` for Enter and nothing for modifier keys, as in the game. MCP `run`, `run_tests`, `run_programs` and `debug` take `keys`, timed key presses with an optional hold for `poll_input` and any-key `user_input`. The call hierarchy merges the callers and callees of every program a file belongs to.

The outline lists `export` assignments, enums with their members, `type` statements and assignments inside `switch`. References and the call hierarchy of an exported function include the member accesses of importing files, such as `game.shoot` after `#import game from "game.src"`, and no longer list the code an `export` statement generates. MCP code tools resolve such names, skip the build output folder, `repl_evaluate` returns the value of a final expression after other statements, and `game_setup_status` notes when the server runs no programs in the game. The scripting guide describes the terminal's output limits and `poll_input`.
