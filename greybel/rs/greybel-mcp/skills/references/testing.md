# Testing and debugging

## `run_tests`

`run_tests` runs one program (`code` or `path`) once per case, from 1 to 50 cases, and reports `2 of 2 cases passed.` with `PASS`/`FAIL` per case; a failing case says why and shows its terminal. Each case has its own `params`, `input` and `keys`, and checks the terminal at exit:

- `expected_output`: the complete terminal text (trailing spaces and final empty lines are ignored),
- `contains` / `excludes`: texts that must or must not appear,
- `expected_exit`: `completion` (default), `crash` (a runtime error) or `any`. `exit` counts as completion, also with a message.

```json
{
  "path": "src/main.src",
  "cases": [
    { "name": "greets", "params": ["ada"], "expected_output": "Hello, ada" },
    { "name": "no argument", "params": [], "contains": ["Usage"] }
  ]
}
```

Keep cases in the project to run them again: `cases_path` reads a JSON file of cases, an array or an object with `cases`, such as `tests/cases.json`; its cases run before those of `cases`.

Use it for behaviour you changed and for edge cases: missing or wrong arguments, empty input, `null` results of API calls. Test pure logic by writing a small test program that imports the library and prints results, then run it with `run_tests`.

## `run` with `programs`

`run` with `programs` instead of `code` or `path` starts 2 to 8 programs at once in one world: a server and its client, a renderer and an input reader, programs that pass data through files. Each program has `name`, `code` or `path`, `params`, `input`, `keys` and `start_delay_seconds`; the result lists each program's ending and terminal. Programs on the same computer see each other's files, so one can write `/home/test/msg.txt` and another read it. Grey Hack programs have no other local channel apart from mail, whose operations have a two-second cooldown. When the programs need input as they go, or one should start only once another is ready, run them as sessions in one group instead (see Interactive sessions).

## `run` with breakpoints

`run` with `breakpoints`, `watch` or `max_stops` stops at the breakpoints and at `debugger` statements. Each stop reports its location, the call stack, the local variables with their types and the values of `watch` expressions, then the program continues; the result ends with the program's ending and terminal.

- A breakpoint is `{"line": 12}`, optionally with `path` (another file), `condition` (`"i == 2"`) and `hit_condition` (`"5"`, `">= 5"`, `"% 5"`).
- `max_stops` (default 20, up to 100) limits the stops; a loop with a breakpoint otherwise stops on every pass.

Prefer breakpoints and `watch` over adding prints when a value is wrong and the cause isn't obvious.

A run reports every stop and continues automatically. To decide at each stop what to look at next, step, or pause a program that hangs, use a session of kind `debug` (see Interactive sessions).

## `world`

`world` describes the simulated world of a seed without running a program: without `ip`, the player's computer (its user, public and LAN IP) and the networks generated so far; with `ip`, a network's router, firewall rules, ports with their services and versions, and devices; with `ip` and `lan_ip`, a computer's users, ports, processes and files. Use it to pick targets for network code and to check what a program changed, such as files it wrote.
