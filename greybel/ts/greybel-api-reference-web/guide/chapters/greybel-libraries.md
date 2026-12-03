# Greybel libraries

Greybel ships GreyScript modules that a program imports by name instead of by path: `greybel:util`, `greybel:terminal` and `greybel:canvas`, and `greybel:admin` in the simulator. The first three talk to Greybel's terminal extension, which Greybel's simulator and Grey Hack with Greybel's message hook have. A build copies them into its output like any other `#import`, so the built program runs in any Grey Hack and needs no files in the game.

```
#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import gfx from "greybel:canvas"
```

The modules are written with Greybel's type syntax, so hover, completion and checks know their functions and types, and the Greybel libraries tab shows them from the same code: [greybel:util](#GREYBEL:UTIL), [greybel:terminal](#GREYBEL:TERMINAL), [greybel:canvas](#GREYBEL:CANVAS) and [greybel:admin](#GREYBEL:ADMIN). A project that turns off types or classes in `greybel.json` can still import them: the modules are always read with every Greybel syntax feature, and the build removes the annotations.

## Terminal extension

The modules print commands in batches, one line each: `char(27)` + `]gb;`, the batch encoded as characters U+4000 to U+BFFF, then `char(7)`. Every number below 16,384 is one character and text retains its characters, so a batch is much shorter than the same commands as decimal text. A terminal with the extension executes the line instead of showing it. A request carries a number, and the terminal sends the response through its input as a line framed the same way, which the next `poll_input` returns once. A terminal without the extension shows command lines as text, so a program sends commands only after [greybel.is_available](#GREYBEL:UTIL_IS_AVAILABLE) returned 1.

The simulator and message hook execute the full command set. A command that fails shows as a line naming its position in the batch and its kind, such as `terminal extension: command 3 (blit): there is no image 7`; the other commands of the batch still run.

## Availability

[greybel.is_available](#GREYBEL:UTIL_IS_AVAILABLE) returns 1 when the terminal has the extension and 0 otherwise. The first call prints an invisible request and waits up to its `timeout` argument, 2 seconds by default, for the response, so without the extension it costs that time and one empty line; in Grey Hack the response usually takes about 0.25 s but has taken over 0.6 s, so pass a lower timeout, such as `greybel.is_available(1)`, only if a slower start without the extension matters more than a wrong result; later calls return the stored result. Select the renderer once at start:

```
#import greybel from "greybel:util"

draw_with_canvas = function()
    print "canvas"
end function

draw_with_text = function()
    print "text"
end function

if greybel.is_available then
    draw_with_canvas
else
    draw_with_text
end if
```

Keys pressed while a request waits are stored. [greybel.poll_input](#GREYBEL:UTIL_POLL_INPUT) returns them first, then reads `poll_input` and drops responses, so a program that sends requests reads keys through it instead of `poll_input`.

## greybel:util

- [greybel.is_available](#GREYBEL:UTIL_IS_AVAILABLE)`(): number`: 1 with the terminal extension, else 0.
- [greybel.patch](#GREYBEL:UTIL_PATCH)`()`: replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait` and starts key capture, described under Key capture below.
- [greybel.poll_input](#GREYBEL:UTIL_POLL_INPUT)`(): string`: `poll_input` with the stored keys first and without responses; after `greybel.patch` it is `poll_input`.
- [greybel.flush](#GREYBEL:UTIL_FLUSH)`()`: prints the queued commands as one line, or as several with a short `wait` between them when they pass 140,000 characters.
- [greybel.version](#GREYBEL:UTIL_VERSION)`(): number|null`: the terminal's extension version after `greybel.is_available`, 0 without the extension.

`greybel:terminal` and `greybel:canvas` queue their commands through `greybel:util`; programs use their functions rather than building commands.
## greybel:terminal

- [term.state](#GREYBEL:TERMINAL_STATE)`(): TerminalState|null`: after `greybel.patch`, the terminal's sizes, dock side, canvas memory, failed commands and truncated output from its newest snapshot, without a request; null before.
- [term.size](#GREYBEL:TERMINAL_SIZE)`(): TerminalSize|null`: the entire usable window's `width` and `height` in pixels, a [TerminalSize](#TERMINALSIZE).
- [term.text_size](#GREYBEL:TERMINAL_TEXT_SIZE)`(): TerminalSize|null`: the text area remaining after the docked region.
- [term.resize](#GREYBEL:TERMINAL_RESIZE)`(width, height)`: resizes the window so its text area has that size, limited to the screen.
- [term.maximize](#GREYBEL:TERMINAL_MAXIMIZE)`()` and [term.restore](#GREYBEL:TERMINAL_RESTORE)`()`: maximize the window or restore it.
- [term.move](#GREYBEL:TERMINAL_MOVE)`(x, y)`: moves the window to that position on the desktop.
- [term.title](#GREYBEL:TERMINAL_TITLE)`(text)`: sets the window's title.
- [term.dock](#GREYBEL:TERMINAL_DOCK)`(side)`: docks the region at `"top"` (the default) or `"bottom"`.
- [term.remove_lines](#GREYBEL:TERMINAL_REMOVE_LINES)`(count)`: removes the last `count` printed lines.
- [term.replace_line](#GREYBEL:TERMINAL_REPLACE_LINE)`(index, text)`: replaces a printed line counted from the end, 0 being the last.
- [term.scroll_lock](#GREYBEL:TERMINAL_SCROLL_LOCK)`(is_locked)`: 1 locks the scroll position, 0 follows new output.

Lines are counted as printed: Grey Hack shows a printed line longer than 256 visible characters or 2,048 tag characters as several terminal lines, but `term.remove_lines` and `term.replace_line` still count it as one.

## Key capture

Without key capture, a response and the player's keys share Grey Hack's one input value, which `poll_input` reads at most every 0.25 s: a key pressed before the program reads a response overwrites it, so the request returns null after its timeout, and only the latest key since the previous read reaches the program.

After [greybel.patch](#GREYBEL:UTIL_PATCH) the terminal sends the program's keys in snapshots instead. A snapshot carries every key press the program has not acknowledged, the keys still pressed, the window and text sizes, the dock side, canvas memory, failed commands and whether Grey Hack truncated an update. The library acknowledges each snapshot it reads with its next command batch, so a snapshot that replaces an unread one still carries its presses. `poll_input` then returns every press in order, then a key that is still pressed, as Grey Hack does; `term.state`, `term.size` and `term.text_size` read the newest snapshot without a request, and after `term.resize`, `term.maximize`, `term.restore` or `term.dock` they wait for the snapshot that reports the new layout. The terminal writes a snapshot only after the program asked for one, so it never reaches a `user_input`; `user_input` pauses key capture while it waits for the line.

`greybel.patch` replaces the built-ins in `globals`, so code in every file calls the library's versions: `print` and `clear_screen` print the queued commands first, so text and drawing keep their order, and `print` counts toward the 160,000 characters of a terminal update. Code that read a built-in with `@` before the patch, such as `f = @print`, retains the built-in. A snapshot is at most about 0.5 s old, as Grey Hack sends a program's output every 0.2 s and `poll_input` reads input every 0.25 s.

```greyscript
#import greybel from "greybel:util"
#import term from "greybel:terminal"

if greybel.is_available then greybel.patch
while true
	key = poll_input
	if key == "Escape" then break
	state = term.state
	if state != null and state.failure_count > 0 then print(state.failures[-1].message)
	wait(0.05)
end while
```

## greybel:canvas

A canvas is a pixel picture in a docked, full-width region separate from the text area. The region's height is the lowest shown canvas bottom, capped to preserve one 24-pixel text line; `term.dock` selects its side. Colors are indices into a palette. Pixels are a list of color indices, row by row, or the string `gfx.encode` makes of such a list, one character per pixel, which is cheaper to store and send again. Drawing goes to a hidden buffer that `gfx.present` shows, so a frame appears at once.

- [gfx.palette](#GREYBEL:CANVAS_PALETTE)`(colors)`: up to 4,096 colors as `"rrggbb"` or `"rrggbbaa"`; alpha `00` is transparent.
- [gfx.canvas](#GREYBEL:CANVAS_CANVAS)`(id, x, y, width, height, scale = 1)`: creates or replaces canvas `id` at `x`, `y` pixels from the region's top left, each canvas pixel drawn as `scale` × `scale` screen pixels (1/256 to 16, in steps of 1/256).
- [gfx.frame](#GREYBEL:CANVAS_FRAME)`(id, pixels)` replaces every pixel; [gfx.patch](#GREYBEL:CANVAS_PATCH)`(id, x, y, width, height, pixels)` replaces a rectangle; [gfx.fill](#GREYBEL:CANVAS_FILL)`(id, x, y, width, height, color)` fills one.
- [gfx.image](#GREYBEL:CANVAS_IMAGE)`(id, width, height, pixels)`: uploads an image once, such as a texture or a sprite. Images and canvases are at most 4,096 pixels per side. An image retains the colors it had at upload; later `gfx.palette` changes do not recolor it.
- [gfx.blit](#GREYBEL:CANVAS_BLIT)`(canvas, image, x, y, width, height, sx, sy, sw, sh, shade = 255)`: draws an image area scaled into the canvas, colors multiplied by `shade` / 255, skipping transparent pixels.
- [gfx.columns](#GREYBEL:CANVAS_COLUMNS)`(canvas, image, columns)`: draws vertical image strips in one command, each a [CanvasColumn](#CANVASCOLUMN) `[x, top, height, source_x, shade]`, such as a raycaster's walls.
- [gfx.spans](#GREYBEL:CANVAS_SPANS)`(canvas, image, spans)`: draws affine horizontal image spans in one command, each a [CanvasSpan](#CANVASSPAN) `[y, x1, x2, u, v, du, dv, shade]` with `u`, `v`, `du` and `dv` in 1/65,536 image pixels (65,536 is one pixel). It draws canvas pixels `x1` through `x2 - 1`, clipped to the canvas, sampling at `u + du * (x - x1)`, `v + dv * (x - x1)`. Each coordinate wraps modulo the image size, including negative values, then floors to select the texel. Transparent texels are skipped and colors are multiplied by `shade` / 255.
- [gfx.lines](#GREYBEL:CANVAS_LINES)`(canvas, lines)`: draws palette-colored lines in one command, each a [CanvasLine](#CANVASLINE) `[x0, y0, x1, y1, color]`. Bresenham includes both endpoints and clipping retains only canvas pixels.
- [gfx.present](#GREYBEL:CANVAS_PRESENT)`(id)` shows the drawn buffer; [gfx.destroy](#GREYBEL:CANVAS_DESTROY)`(id)` removes the canvas; [gfx.flush](#GREYBEL:CANVAS_FLUSH)`()` prints queued commands without showing anything, such as after uploading images.

The drawing commands are queued and printed together, so a frame is one line: `gfx.present`, `gfx.destroy`, `gfx.flush`, any `greybel:terminal` command and every request print the queue.

Pass pixels as a `gfx.encode` string and encode an image once: in Grey Hack a full 320 × 200 `gfx.frame` took about 3 ms of script work from a `gfx.encode` string and 290 ms from a list of 64,000 indices. `gfx.spans` removes the need to prebuild rotated texture rows for Doom-style floors and ceilings, and `gfx.lines` removes GreyScript's per-pixel line loop and the full pixel string.

Uploading textures once and drawing walls with `gfx.columns` moves the per-pixel work out of GreyScript: a frame sends a few entries per column instead of a rich-text cell per pixel.

## Limits

Canvas buffers and images of one terminal share 16,777,216 bytes: an image uses 4 bytes per pixel and a canvas 8, for its hidden and its shown buffer. A command that would pass the budget fails with `terminal extension: canvas and image buffers would use more than 16777216 bytes`; `gfx.destroy` frees a canvas, and uploading an image again under the same `id` replaces it. The simulator and the message hook enforce the same budget, and Greybel MCP's `performance` reports the use at the end of a run.

Command lines are printed lines, so they count toward Grey Hack's 160,000 characters per terminal update, described in the GreyScript chapter's `Terminal output` section. An update over that drops its oldest lines, command lines included, and a command line cut at its start shows as text. `greybel:canvas` splits the commands it queues so each update stays below 140,000 characters, waiting between the parts, but the program's own prints in the same update count too: `wait` between large prints and drawing. One command is never split across lines, so an image of more pixels than the limit (about 140,000) has to be uploaded as several images. Greybel MCP's `performance` warns about updates over the limit that contained command lines.

## greybel:admin

`#import admin from "greybel:admin"` gives the `admin` object that sets up and inspects the simulated world: the clock and date, networks and their computers, economy state and actions the game has only in its interface (see "Simulated world administration" in the Tools chapter and the [admin](#ADMIN), [adminNetwork](#ADMINNETWORK) and [adminComputer](#ADMINCOMPUTER) types on [greybel:admin](#GREYBEL:ADMIN)'s page in the Greybel libraries tab). It is `null` when the host turns administration off. Only the simulator has this module: a build, its installer and a run in the game refuse a program that imports it.

```
#import admin from "greybel:admin"

print admin.networks
admin.tick(60)
```
