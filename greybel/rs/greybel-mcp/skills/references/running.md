# Running programs

## `run`

`run` executes `code` or a file in the simulated world and returns how it ended and the final terminal text:

```
The program completed.

Terminal:
hi Ada
```

A runtime error reads `The program failed: Type Error (while attempting to look up len)` followed by `at code.src:2:9`; a run past `timeout_seconds` reads `The program was terminated after 10 seconds.`. These are results of the program, not failures of the tool. The terminal text is what remains on screen at the end: `clear_screen` and `print(text, true)` remove earlier lines, so print what you need to see last, or test it with `run_tests`.

## Arguments and input

- `params`: the program's arguments, `["-v", "target"]` for `params[0]` and `params[1]`.
- `input`: lines returned by `user_input` calls in order. When they run out, `user_input` returns an empty string, as cancelled input does in the game.
- `keys`: key presses for `poll_input` and for `user_input` with its any-key argument set (`user_input("", false, true)`), each with a name and an optional `at_seconds` and `duration_seconds`: `{"key": "w", "at_seconds": 0.5}`. Names are those `poll_input` returns: a character such as `w`, `Space`, `Enter`, `UpArrow`, `LeftArrow`, `Escape`, `F1`. `poll_input` returns the last key pressed since the previous poll, else a key still held down, and an empty string when called within 250 ms of the previous call. `input` lines never reach `poll_input`.

A program that loops on `poll_input` needs keys with `at_seconds` spread over the run and a way to end, such as a quit key, or it runs until the timeout.

## Rich-text output

Grey Hack's terminal draws TextMeshPro tags such as `<color=#ff0000>`, `<b>`, `<size=24>`, `<mark=#00ff0080>`, `<pos=10%>` and `<voffset=1em>`. `run` always adds notes on tags the game would show as text or change, such as a `<size>` above 60.

- `report: true` adds each styled line's parts with their colors, sizes and positions, plus layout notes: wrapping, text past the window's edges, overlapping glyphs, lines Grey Hack splits and lines scrolled out of view.
- `screenshot: true` adds a PNG of the terminal window drawn with the game's fonts and colors. Look at it whenever the visual result matters, such as for menus, tables, art or games.
- `window_width` and `window_height` (default 1000 × 600 pixels) set the window size for both.

## Terminal limits

Read the `Terminal output` section of the `greyscript` guide chapter before writing output-heavy programs. In short: prints are sent to the terminal in batches (every 200 ms of running, at each `wait` or `user_input`, and at exit), a batch keeps at most 160,000 characters (tags included) and drops the oldest when a program prints more, long lines are split, and `<size>` stops at 60. `run` reports when output was dropped.
