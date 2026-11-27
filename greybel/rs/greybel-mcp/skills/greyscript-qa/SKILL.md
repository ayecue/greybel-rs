---
name: greyscript-qa
description: Tests and debugs GreyScript programs for the game Grey Hack in Greybel's simulated world with the Greybel MCP tools. Use when asked to test a Grey Hack script, write test cases, reproduce or track down a bug, check a fix, verify terminal output and rich-text rendering, test keyboard-driven programs that use poll_input, or test programs that work together through files or network services.
metadata:
  generator: greybel
---

# GreyScript QA

Find out whether a GreyScript program does what it should, and why not when it doesn't, by running it in Greybel's simulated Grey Hack world.

## Workflow

1. **Learn what the program should do**: its arguments, its input, its output, what it changes in the world (files, users, processes). Read the entry file and `greybel.json`.
2. **Check first.** `check` the entry file; analyzer errors often explain a failure without running anything.
3. **Write cases** with `run_tests`: the normal path, missing or wrong `params`, empty or unexpected `input`, and API results that can be `null` or error strings. Use `expected_output` for exact output, `contains`/`excludes` otherwise, and `expected_exit: "crash"` where a runtime error is the expected result.
4. **Look at the output** for programs with formatted or colored output: `run` with `report: "summary"` for counts and layout notes, `report: "styles"` to add each line's styles, `screenshot: true` for the picture and `screenshot_path` to save it (`ignore_overlaps` for layouts that overlap on purpose). Fix lines that wrap, overlap, leave the window, or are split or dropped by the terminal's limits.
5. **Drive interactive programs** with `input` for `user_input` and timed `keys` for `poll_input`. A `poll_input` loop sees at most one key per 250 ms; give it a quit key so the run ends before the timeout. When the next input depends on what the program printed, use a `session_start` session and answer each prompt with `session_input`.
6. **Test cooperating programs** together with the `programs` of `run`, with `start_delay_seconds` to order them, or as sessions in one `group` to give each input as it goes and start the next one when `session_wait` sees `until_output`. Use `world` to inspect the files and services they create; a fixed `seed` reproduces the same world between runs.
7. **Debug a failure** with `run` and `breakpoints`: a breakpoint (with a `condition` for loops) before the failing line and `watch` expressions for the values involved. To inspect state at a stop, step, or pause an unresponsive program, start a session of kind `debug` instead; a `repl` session tries API calls step by step.
8. **Report** each case's result, the steps to reproduce every failure, the cause when found, and what wasn't tested. Simulation isn't the game: name what only the real game can confirm, and use `greyhack-qa` for that.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [Running programs](references/running.md): `run`, `params`, `input`, `keys`, rich text, terminal limits
- [Testing and debugging](references/testing.md): `run_tests`, `run` with `programs` or breakpoints, `world`
- [Interactive sessions](references/sessions.md): input on request, pausing, stepping, evaluating
- [Checking and fixing code](references/diagnostics.md): `check`, quick fixes, `@ignore`, strict mode
