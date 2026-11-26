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
ts/greybel-api-reference-web: patch
---

`poll_input` receives the keys pressed on the terminal in the web editor and VS Code: io protocol 1.1 adds `PollKey`, to which the page responds as Grey Hack's terminal does, with the last key pressed since the previous poll, else the key that is down, so a key repeats on every poll while it is down and presses don't stack up. `poll_input` returns `Enter` for Enter and nothing for modifier keys, as in the game. MCP `run`, each of its `programs`, and `run_tests` take `keys`, timed key presses with an optional duration for `poll_input` and any-key `user_input`.

The scripting guide describes the terminal's output limits and `poll_input`.
