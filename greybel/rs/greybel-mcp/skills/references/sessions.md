# Interactive sessions

A session is a program that continues running between tool calls, so input can be given when the program requests it instead of all at once. `run` and `run_tests` accept their `input` and `keys` in advance; use a session when the input depends on what the program printed, when the user should respond, or to explore step by step.

## Starting

`session_start` takes `code`, `path` or `project` like `run`, plus `kind`:

- `run` (default): the program runs; a `user_input` it asks for waits for session_input.
- `debug`: also stops at `breakpoints` and `debugger` statements, and can be paused and stepped. Each stop shows its location, the call stack, the local variables and the `watch` values.
- `repl`: runs the code (or nothing) to its end and stops there; `session_evaluate` then runs more code in that state. A final expression returns its value (`Value: 42 (number)`), statements return what they printed, and variables and functions stay for later evaluations.

```json
{ "kind": "repl", "code": "router = get_router(\"12.12.12.12\")" }
```

`in_game: true` runs the session in the player's Grey Hack single-player save instead of the simulated world; it needs a server started with `greybel mcp --allow-game`. `input` and `keys` given here are read first, before the session waits for more.

## The state

Every reply starts with the session's state, then `Printed:` with the output since the previous reply:

- `Session 1 is running.`: it is still working; `session_wait` lets it run longer.
- `Session 1 waits for a line of input after the prompt "Name:"`: answer with `session_input` and `line`. Hidden input, such as a password, says so.
- `Session 1 waits for a key press`: answer with `session_input` and `key`, a character such as `w` or a name such as `Enter`.
- `Session 1 is stopped at main.src:12:3 (breakpoint).` with calls, locals and watch values; `Session 1 is ready` for a `repl` session.
- `Session 1 has ended.` with how and the whole terminal; the session is gone.

Each call lets the program run up to `wait_seconds` (default 3, at most 120), and returns earlier when it stops, waits for input or ends.

## Giving input

- `session_input` with `line` answers a waiting `user_input`; with `key` an any-key `user_input` or the next `poll_input`. Input given while the program doesn't wait is read by its next read or poll.
- When the input should come from the user and you don't know it, ask the user, then send their answer. Never guess passwords or other secrets.
- `prompt_user: true` on session_start makes the server ask the user itself through the client's input dialog (MCP elicitation), so the program's prompt goes straight to the user. Clients without that dialog get the prompt back as usual, with a note saying so; a user who declines leaves the program waiting.

## Several programs together

Sessions of one seed run in one world, so a server and its client in two sessions see each other's files and services. Give them a `group` to handle them together:

- `session_start` with `group: "net"` for each program; `project` with `all_entries: true` starts every entry of a project in one group, named after the project folder.
- `session_wait` with `group` returns when one of them stops, waits for input or ends, with every member's state and new output. With `until_output`, it waits until one of them prints that text, such as "listening" from a server that is ready, so the next program starts at the right moment.
- `session_list` shows every session with its kind, group, program and state; `session_pause` and `session_end` take `group` as well.

```json
{ "group": "net", "until_output": "listening", "wait_seconds": 10 }
```

## Debugging

- `session_pause` stops a running `debug` session wherever it is, for example in an endless loop.
- `session_step` with `step` `over` (default), `into` or `out`; `session_continue` runs on until the next stop.
- `session_evaluate` runs code where the program is stopped and can change its variables.
- `session_breakpoints` replaces the breakpoints; an empty list removes them.

## Looking and ending

- `session_screen` returns the terminal as it is, with `report`, `screenshot` and `screenshot_path` as for `run`, and with `frames` the frames since the previous `session_screen` with `frames`. To watch a game: `session_input` keys, then `session_screen` with `frames`.
- `stream: true` on `session_start` streams the terminal live until the session ends and the reply gives the address: a page at `/` for a browser, Motion JPEG at `/stream.mjpeg` (browsers, VLC, OBS), YUV4MPEG2 at `/stream.y4m` (VLC; `ffmpeg -i http://127.0.0.1:PORT/stream.y4m game.mp4` records it in any format) and the latest frame at `/frame.png`. `stream_port` picks the port. The stream is for people; you see frames through `session_screen`.
- `session_end` terminates the program and returns its terminal. End sessions you no longer need: at most 8 run at once, and a session no call reaches for 10 minutes ends by itself.
