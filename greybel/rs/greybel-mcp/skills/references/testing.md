# Testing and debugging

## `run_tests`

`run_tests` runs one program (`code`, `path`, or `project` with `entry`) once per case, from 1 to 50 cases, and reports `2 of 2 cases passed.` with `PASS`/`FAIL` per case; a failing case says why and shows the last 20 lines of its terminal. `terminal: "text"` shows only lines with letters or digits, useful for programs that draw with block characters; `terminal: "none"` omits the terminal. Each case has its own `params`, `input` and `keys`, and checks the terminal at exit. For key-driven `poll_input` cases, `at_poll` (with `polls` for a key that remains down) makes a key arrive on a numbered poll rather than at a time, so the result does not depend on frame phase. The top-level `timeout_seconds` applies to every case by default; a case's own `timeout_seconds` overrides it. `in_game: true` runs every case in Grey Hack one after another (needs `greybel mcp --allow-game` and a single-player game); since start-up time varies there, give key-driven cases `keys_from: "first_output"` or `{"output": "Ready"}`, and `at_poll` is refused in the game.

- `expected_output`: the complete terminal text (trailing spaces and final empty lines are ignored),
- `contains` / `excludes`: texts that must or must not appear,
- `numbers`: numbers that must be in a range, each the number after a text, `{"after": "walked ", "min": 32, "max": 200}`; the last occurrence of the text counts, so a program can print a measured value, such as a distance or a frame time, and the case checks it without an exact `contains`,
- `screenshot_path`, and `compare_image` with `compare_path`: save the terminal at exit as a PNG (drawn by Grey Hack in an in-game run) and compare it with a picture, so one call captures several views, one per case's `params`; paths in a cases file are relative to it,
- `window_width` / `window_height`: the terminal window in pixels, default 1000 × 600 as for `run`, which sets where screenshots and comparisons wrap lines, the size `greybel:terminal` reports and, in-game, the size Grey Hack lays the program's terminal out at; the top-level values apply to every case and a case's own values override them, so a rich-text layout can be tested at the player's maximised window,
- `expected_exit`: `completion` (default), `crash` (a runtime error) or `any` (either completion or a runtime crash, but not a timeout or launch failure). `exit` counts as completion, also with a message.

```json
{
  "path": "src/main.src",
  "timeout_seconds": 10,
  "cases": [
    { "name": "greets", "params": ["ada"], "expected_output": "Hello, ada" },
    { "name": "no argument", "params": [], "contains": ["Usage"] },
    { "name": "slow case", "timeout_seconds": 30, "contains": ["Done"] }
  ]
}
```

Cases can stay in the project to run again: `cases_path` reads a JSON file of cases, an array or an object with `cases`, such as `tests/cases.json`; its cases run before those of `cases`, and a case's `path` in it is relative to the cases file (`"../src/main.src"` from `tests/cases.json`), while an inline case's `path` is relative to the current folder. A case file can mix cases that use the global timeout with cases that override it:

```json
{
  "cases": [
    { "name": "global timeout", "expected_output": "Done" },
    { "name": "longer timeout", "timeout_seconds": 30, "expected_output": "Done" }
  ]
}
```

Use it for behaviour you changed and for edge cases: missing or wrong arguments, empty input, `null` results of API calls. Test pure logic by writing a small test program that imports the library and prints results, then run it with `run_tests`.

## `run` with `programs`

`run` with `programs` instead of a single `code`, `path` or `project` source starts 2 to 8 programs at once in one world: a server and its client, a renderer and an input reader, programs that pass data through files. Each program has `name`, a `code`, `path` or `project` source, `params`, `input`, `keys` and `start_delay_seconds`; the result lists each program's ending and terminal. `in_game`, debugging options, output capture (`report`, `screenshot`, `screenshot_path`, `text_path` or `compare_image`), `terminal` values other than `auto`, profiling options, `repeat` and `frames` require one program and are rejected with `programs`. Programs on the same computer see each other's files, so one can write `/home/test/msg.txt` and another read it. Grey Hack programs can exchange values through mail, whose operations have a two-second cooldown, and a program shares the `get_custom_object` map with every program it launches. When the programs need input as they go, or one should start only once another is ready, run them as sessions in one group instead (see Interactive sessions).

## `run` with breakpoints

`run` with `breakpoints`, `watch` or `max_stops` stops at the breakpoints and at `debugger` statements. Each stop reports its location, the call stack, the local variables with their types and the values of `watch` expressions, then the program continues; `locals: false` omits the local variables while retaining the location, call stack and watch values. The result ends with the program's ending and terminal. If the run never stops, the result says whether each breakpoint resolved to a statement, gives its moved line when applicable, and distinguishes statements never reached from invalid lines.

- A breakpoint is `{"line": 12}`, optionally with `path` (another file), `condition` (`"i == 2"`) and `hit_condition` (`"5"`, `">= 5"`, `"% 5"`). After the stops the result says how often each breakpoint's statement ran and how often its condition was true, such as `Breakpoint src/input.src:46 was reached 53 times; its condition polled.len > 0 was never true.`, or that it was never reached.
- `max_stops` (default 20, up to 100) limits the stops; a loop with a breakpoint otherwise stops on every pass.

Prefer breakpoints and `watch` over adding prints when a value is wrong and the cause isn't obvious.

A run reports every stop and continues automatically. To decide at each stop what to look at next or to step, use a session of kind `debug`; a normal `run` session can pause and resume a program that hangs (see Interactive sessions).

## `world`

`world` with its default `action: "inspect"` describes the simulated world of a seed without running a program: without `ip`, the player's computer (its user, public and LAN IP) and the networks generated so far; with `ip`, a network's router, firewall rules, ports with their services and versions, and devices; with `ip` and `lan_ip`, a computer's users, ports, processes and files. `path` lists the files below one folder instead, to a depth of three folders, on that computer or else on the player's, such as an asset folder or a folder a program wrote to. `limit` caps the networks or files listed (default 30, range 1 to 500). Use it to pick targets for network code and to check what a program changed, such as files it wrote.

`action: "list"` lists saved worlds and whether each server is running. `action: "delete"` deletes the saved world of `seed`; a running server is refused unless `stop: true`, which stops it and interrupts its programs. Get the user's approval before deleting state or interrupting programs.
