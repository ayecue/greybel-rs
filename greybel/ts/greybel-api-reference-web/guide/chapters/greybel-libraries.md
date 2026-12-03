# Greybel libraries

Greybel ships GreyScript modules that a program imports by name instead of by path: `greybel:util`, `greybel:terminal` and `greybel:canvas`, and `greybel:admin` in the simulator. The first three talk to Greybel's terminal extension, which Greybel's simulator and Grey Hack with Greybel's message hook have. A build copies them into its output like any other `#import`, so the built program runs in any Grey Hack and needs no files in the game.

```
#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import gfx from "greybel:canvas"
```

The modules are written with Greybel's type syntax, so hover, completion and checks know their functions and types, and the Greybel libraries tab shows them from the same code: [greybel:util](#GREYBEL:UTIL), [greybel:terminal](#GREYBEL:TERMINAL), [greybel:canvas](#GREYBEL:CANVAS) and [greybel:admin](#GREYBEL:ADMIN). A project that turns off types or classes in `greybel.json` can still import them: the modules are always read with every Greybel syntax feature, and the build removes the annotations.

## Terminal extension

The modules print commands in batches, one line each: `char(27)` + `]gb;`, a header, `|`, every number of the batch as decimal text separated by commas, `|`, the batch's text and pixels, then `char(7)`. Pixels are characters U+4000 to U+BFFF, one per pixel. A terminal with the extension executes the line instead of showing it. A request is such a line in a `user_input` prompt, and the terminal sends the response, a line framed the same way, as that `user_input`'s text. A terminal without the extension shows command lines as text, so a program sends commands only after [greybel.init](#GREYBEL:UTIL_INIT) returned 1.

The simulator and message hook execute the full command set. A command that fails shows as a line naming its position in the batch and its kind, such as `terminal extension: command 3 (blit): there is no image 7`; the other commands of the batch still run.

## Availability

[greybel.init](#GREYBEL:UTIL_INIT) returns 1 when the terminal has the extension and 0 otherwise. The first call sends a request as a `user_input` prompt: a terminal with the extension responds within one frame (about 8 ms in Grey Hack at 120 frames per second, 17 ms at 60) without showing the prompt; a vanilla terminal shows "Press any key to continue" and `init` returns 0 after the player presses a key. Later calls return the first result without a prompt. Select the renderer once at start:

```
#import greybel from "greybel:util"

draw_with_canvas = function()
    print "canvas"
end function

draw_with_text = function()
    print "text"
end function

if greybel.init then
    draw_with_canvas
else
    draw_with_text
end if
```

With the extension, `init` replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait` with the library's versions, described under Snapshots below.

## greybel:util

- [greybel.init](#GREYBEL:UTIL_INIT)`(): number`: 1 with the terminal extension, else 0; with it, replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait`.
- [greybel.poll_input](#GREYBEL:UTIL_POLL_INPUT)`(): string`: after `greybel.init` it is `poll_input`: the oldest unread key press, else the latest key down, else `""`.
- [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY)`(): list<KeyHistoryEntry>`: the presses `poll_input` didn't return yet, each with its `key` and its `age` in milliseconds; they count as read afterwards.
- [greybel.pressed_keys](#GREYBEL:UTIL_PRESSED_KEYS)`(): list<string>`: the keys down now, oldest press first, such as `["w", "LeftArrow"]`; `[]` without the extension.
- [greybel.is_pressed](#GREYBEL:UTIL_IS_PRESSED)`(key: string): number`: 1 when `key` is in `greybel.pressed_keys`.
- [greybel.flush](#GREYBEL:UTIL_FLUSH)`()`: prints the queued commands as one line, or as several with a short `wait` between them when they pass 140,000 characters.
- [greybel.version](#GREYBEL:UTIL_VERSION)`(): number|null`: the terminal's extension version after `greybel.init`, 0 without the extension.
- [greybel.Transaction](#TRANSACTION): `Transaction.create()`, then `begin()` and `commit()`, which returns a [TransactionResult](#TRANSACTIONRESULT); described under Transactions and uploads below.
- [greybel.upload](#GREYBEL:UTIL_UPLOAD)`(pack): TransactionResult|null`: uploads the images of a `build.pack` entry, given its generated module, into the open transaction or as a transaction of its own.
- [greybel.on](#GREYBEL:UTIL_ON)`(name, callback)` and [greybel.off](#GREYBEL:UTIL_OFF)`(name, callback)`: add and remove a callback for the library's events `"upload"`, `"transaction"` and `"wait"`.

`greybel:terminal` and `greybel:canvas` queue their commands in the same queue; programs use their functions and classes rather than building commands.

## greybel:terminal

- [term.state](#GREYBEL:TERMINAL_STATE)`(): TerminalState|null`: after `greybel.init`, the terminal's sizes, dock side, canvas memory, failed commands, truncated updates and missed key presses from its newest snapshot, without a request; null without the extension.
- [term.size](#GREYBEL:TERMINAL_SIZE)`(): TerminalSize|null`: the entire usable window's `width` and `height` in pixels, a [TerminalSize](#TERMINALSIZE), from the newest snapshot; right after `term.resize`, `term.maximize`, `term.restore` or `term.dock` it sends a request, to which the terminal responds once the window's animation ends.
- [term.text_size](#GREYBEL:TERMINAL_TEXT_SIZE)`(): TerminalSize|null`: the text area remaining after the docked region.
- [term.resize](#GREYBEL:TERMINAL_RESIZE)`(width, height)`: resizes the window so its text area has that size, limited to the screen.
- [term.maximize](#GREYBEL:TERMINAL_MAXIMIZE)`()` and [term.restore](#GREYBEL:TERMINAL_RESTORE)`()`: maximize the window or restore it.
- [term.move](#GREYBEL:TERMINAL_MOVE)`(x, y)`: moves the window to that position on the desktop.
- [term.title](#GREYBEL:TERMINAL_TITLE)`(text)`: sets the window's title.
- [term.dock](#GREYBEL:TERMINAL_DOCK)`(side)`: docks the region at `term.DockSide.Top` (the default) or `term.DockSide.Bottom`. `term.DockSide` is the enum of the extension's dock sides; `TerminalState.dock` is one of its values too.
- [term.remove_lines](#GREYBEL:TERMINAL_REMOVE_LINES)`(count)`: removes the last `count` printed lines.
- [term.replace_line](#GREYBEL:TERMINAL_REPLACE_LINE)`(index, text)`: replaces a printed line counted from the end, 0 being the last.
- [term.scroll_lock](#GREYBEL:TERMINAL_SCROLL_LOCK)`(is_locked)`: 1 locks the scroll position, 0 follows new output.

Lines are counted as printed: Grey Hack shows a printed line longer than 256 visible characters or 2,048 tag characters as several terminal lines, but `term.remove_lines` and `term.replace_line` still count it as one.

## Snapshots

After [greybel.init](#GREYBEL:UTIL_INIT) returned 1 the terminal writes a snapshot into the program's input whenever something changes and it shows no prompt: a key goes down or up, the window's layout changes, a command fails, a transaction ends or the canvas memory changes. Grey Hack's input stores one text, so `poll_input`, which reads input at most every 0.25 s, gets the newest snapshot. A snapshot carries the keys down, the key presses of the last second (each with an `id` and the time it was pressed), the failed commands and transaction results of the last second, the window and text sizes, the dock side, the canvas memory and how many terminal updates Grey Hack truncated. The library takes the entries past the last `id` it read, so nothing needs acknowledging; a program that reads no snapshot for over a second misses the presses that expired meanwhile, which `term.state.missed_press_count` counts.

`poll_input` returns every press in order, then the latest key that is still pressed, as Grey Hack does; [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY) returns the unread presses with their age in milliseconds, for programs that time their input. `term.state`, `term.size` and `term.text_size` read the newest snapshot without a request. `user_input` without a request ends the snapshots so the typed line reaches the program, and the library's `user_input` starts them again afterwards.

Grey Hack's terminal tracks one pressed key: a new key replaces it, and releasing that key ends it although another is still down, so a program can't walk and turn at once. After `greybel.init` the terminal tracks every key from its press to its release instead, and a snapshot carries them all; [greybel.pressed_keys](#GREYBEL:UTIL_PRESSED_KEYS) returns them in press order and [greybel.is_pressed](#GREYBEL:UTIL_IS_PRESSED) checks one. Releasing every key needs the terminal's focus: when the window loses it, no key is down. The simulator and the web editor report every key down too; VS Code's terminal and the CLI terminal report no key releases, so there `greybel.pressed_keys` stays empty and `poll_input` returns presses only.

```greybel
#import greybel from "greybel:util"
greybel.init
while true
	if greybel.is_pressed("w") then walk
	if greybel.is_pressed("LeftArrow") then turn(-1)
	if greybel.is_pressed("RightArrow") then turn(1)
	wait(0.03)
end while
```

`greybel.init` replaces the built-ins in `globals`, so code in every file calls the library's versions: `print` and `clear_screen` print the queued commands first, so text and drawing stay in order, and `print` counts toward the 160,000 characters of a terminal update. Code that read a built-in with `@` before `init`, such as `f = @print`, retains the built-in.

```greyscript
#import greybel from "greybel:util"
#import term from "greybel:terminal"

greybel.init
for frame in range(1, 200)
	key = poll_input
	if key == "Escape" then break
	state = term.state
	if state != null and state.failure_count > 0 then print("Failed: " + state.failures[-1].kind)
	wait(0.05)
end for
```

Requests that wait for their response (`greybel.init`, `Transaction.commit`, `term.size` and `term.text_size` after a window command) travel as `user_input` prompts whose text is the request's command line: the terminal hides the prompt, takes the player's keys into the next snapshot meanwhile, Enter included, and responds in the frame the request arrives. Ctrl+C still ends the program.

Two rare cases remain. A snapshot that the terminal writes just as the program ends can become bash's next command line; it can't run anything, and the terminal hides bash's `command not found` line for it, but the shell shows one more prompt line. A program that another script starts with `launch` returns to that script instead of bash, so the terminal writes snapshots until the script shows a prompt, and the script's `poll_input` can return them meanwhile.

## greybel:canvas

A canvas is a pixel picture in a docked, full-width region separate from the text area. The region's height is the lowest shown canvas bottom, capped to preserve one 24-pixel text line; `term.dock` selects its side. Colors are indices into a palette. Pixels are a list of color indices, row by row, or the string `gfx.encode` makes of such a list, one character per pixel, which is cheaper to store and send again. Drawing goes to a hidden buffer that `show` shows, so a frame appears at once.

```greyscript
#import greybel from "greybel:util"
#import gfx from "greybel:canvas"

gfx.palette(["101010", "d03030", "30a0d0", "f0f0f0"])
view = gfx.Canvas.create(0, 0, 320, 200, 2)
wall = gfx.Image.create(2, 2, gfx.encode([1, 2, 2, 1]))
greybel.flush

view.fill(0, 0, 320, 200, 0)
view.blit(wall, 100, 60)
view.blit(wall, 140, 60, 32, 32, 0, 0, 2, 2, 128)
view.show
view.destroy
```

- [gfx.palette](#GREYBEL:CANVAS_PALETTE)`(colors)`: up to 4,096 colors as `"rrggbb"` or `"rrggbbaa"`; alpha `00` is transparent. Images and canvases store palette indices, so a new palette recolors every canvas at its next `show`, as a VGA palette switch or Doom's pain and pickup flashes do.
- [gfx.Canvas](#CANVAS)`.create(x, y, width, height, scale = 1)`: a canvas at `x`, `y` pixels from the region's top left, each canvas pixel drawn as `scale` × `scale` screen pixels (1/256 to 16, in steps of 1/256). It has the fields `id`, `x`, `y`, `width`, `height` and `scale`; [move](#CANVAS_MOVE)`(x, y, width, height, scale)` places and sizes it again.
- [frame](#CANVAS_FRAME)`(pixels)` replaces every pixel; [patch](#CANVAS_PATCH)`(x, y, width, height, pixels)` replaces a rectangle; [fill](#CANVAS_FILL)`(x, y, width, height, color)` fills one.
- [gfx.Image](#IMAGE)`.create(width, height, pixels)`: uploads an image once, such as a texture or a sprite, with the fields `id`, `width` and `height`. Images and canvases are at most 4,096 pixels per side. An image stores palette indices, so it draws with the palette current at drawing and showing. [Image.reserve](#IMAGE_RESERVE)`(id, width, height)` declares an image that `greybel.upload` sends, as `build.pack` modules do.
- [blit](#CANVAS_BLIT)`(image, x, y, width, height, sx, sy, sw, sh, shade = 255)`: draws an image area scaled into the canvas, shaded by `shade` (see [shading](#CANVAS_SHADING)), skipping transparent pixels. Without a size it draws the entire image at its own size.
- [columns](#CANVAS_COLUMNS)`(image, columns)`: draws vertical image strips in one command, each a [CanvasColumn](#CANVASCOLUMN) `[x, top, height, source_x, v, dv, shade]`, such as a raycaster's walls. As Doom's `R_DrawColumn`, a strip starts at image row `v` and steps `dv` rows per canvas pixel, both in 1/65536 image pixels, and rows wrap at the image's height, so a clipped wall piece starts at its first visible row and a texture repeats down a tall wall without rolled copies. `v = 0` and `dv = floor(image.height * 65536 / height)` stretch the image column over the strip.
- [spans](#CANVAS_SPANS)`(image, spans)`: draws affine horizontal image spans in one command, each a [CanvasSpan](#CANVASSPAN) `[y, x1, x2, u, v, du, dv, shade]` with `u`, `v`, `du` and `dv` in 1/65,536 image pixels (65,536 is one pixel). It draws canvas pixels `x1` through `x2 - 1`, clipped to the canvas, sampling at `u + du * (x - x1)`, `v + dv * (x - x1)`. Each coordinate wraps modulo the image size, including negative values, then floors to select the texel. Transparent texels are skipped and `shade` applies as for `blit`.
- [shading](#CANVAS_SHADING)`(table)`: how later `blit`, `columns` and `spans` apply their `shade`. With `null`, the default, colors are multiplied by `shade` / 255, so dark colors only darken. With a [gfx.LightTable](#LIGHTTABLE), the shade picks row `floor(shade * levels / 256)` of the table, which maps each drawn pixel's palette index to another, as Doom's `COLORMAP` light does: dark reds turn brown instead of black. `fill`, `frame`, `patch` and `lines` draw unshaded.
- [gfx.LightTable](#LIGHTTABLE)`.create(levels, entries)`: uploads `levels` rows of palette indices, each as long as the palette, the darkest first, so shade 255 is the last row; Doom's `COLORMAP` rows go in reverse (its row 0 is full light). The terminal checks the length against the palette when a canvas draws with the table and fails the drawing command with `light table 1 has 3 entries; 2 levels of the palette's 3 colors need 6`. [LightTable.reserve](#LIGHTTABLE_RESERVE)`(id, levels)` declares one that `greybel.upload` sends, as `build.pack` modules do.
- [lines](#CANVAS_LINES)`(lines)`: draws palette-colored lines in one command, each a [CanvasLine](#CANVASLINE) `[x0, y0, x1, y1, color]`. Bresenham includes both endpoints and clipping retains only canvas pixels.
- [show](#CANVAS_SHOW)`()` shows the drawn buffer; [destroy](#CANVAS_DESTROY)`()` removes the canvas.

```greyscript
gfx.palette(playpal[0])
light = gfx.LightTable.create(32, colormap_rows)
view.shading(light)
view.columns(wall, columns)        // each column's shade picks a light row
gfx.palette(playpal[3])            // a pain flash: the next show recolors the frame
```

A palette color with alpha between `01` and `fe` still blends over what is drawn; that pixel stores the blended color instead of an index, so a later palette change does not recolor it.

Canvases and images get their ids from the library, from 1 up. Light tables get theirs the same way, skipping the ids `LightTable.reserve` declared. A new canvas takes the id of a destroyed one first; a method of a destroyed canvas stops the program with `Runtime error: canvas 3 was destroyed`. Image ids are never reused, and `Image.create` skips the ids `Image.reserve` declared; a second image with a declared id stops the program with an error that names both.

The drawing commands are queued and printed together, so a frame is one line: `show`, `destroy`, `greybel.flush`, any `greybel:terminal` command and every request print the queue.

Pass pixels as a `gfx.encode` string and encode an image once: in Grey Hack a full 320 × 200 `frame` took about 3 ms of script work from a `gfx.encode` string and 290 ms from a list of 64,000 indices. `spans` removes the need to prebuild rotated texture rows for Doom-style floors and ceilings, and `lines` removes GreyScript's per-pixel line loop and the full pixel string.

Uploading textures once and drawing walls with `columns` moves the per-pixel work out of GreyScript: a frame sends a few entries per column instead of a rich-text cell per pixel.

## Transactions and uploads

A command line that Grey Hack drops or cuts (see Limits below) is lost without an error. For commands that belong together, such as a level's palette and textures, a [greybel.Transaction](#TRANSACTION) reports whether all of them arrived and ran:

```greyscript
#import greybel from "greybel:util"
#import gfx from "greybel:canvas"

level = {"palette": ["000000", "ffffff"], "pictures": [[2, 2, gfx.encode([0, 1, 1, 0])]]}
if not greybel.init then exit("This program needs Greybel's terminal extension.")
transaction = greybel.Transaction.create
for attempt in range(1, 3)
	transaction.begin
	gfx.palette(level.palette)
	textures = []
	for picture in level.pictures
		textures.push(gfx.Image.create(picture[0], picture[1], picture[2]))
	end for
	result = transaction.commit
	if result.is_applied then break
end for
if not result.is_applied then exit("Level upload failed: " + result.reason)
```

`begin` prints the queued commands and opens the transaction; the terminal collects the canvas and image commands queued until `commit` (`gfx.palette`, `Image.create` and every `Canvas` method) and runs them in order in one frame once every one of them arrived; if any is missing, it runs none. The `greybel:terminal` commands and the requests (`term.size`, `term.text_size`) run at once, also inside the transaction, and don't count, so a program can update a progress line with `term.replace_line` while its images wait for the commit. `commit` returns a [TransactionResult](#TRANSACTIONRESULT):

- `is_applied`: 1 when every command arrived and ran.
- `reason`: empty when applied; else `incomplete: <arrived> of <expected> commands arrived`, `the transaction's commands would use more than 16777216 bytes`, `no Commit within 30 s`, `the terminal sent <message>` when it rejected the request, or `the terminal extension is unavailable` (the commands were still queued, so a fallback renderer can branch on it).
- `arrived` and `expected`: the commands the terminal received and the commands the transaction counted.
- `failures`: the commands that failed while running, such as a blit of a missing image, as maps with `kind`. They don't undo the others.

A transaction never retries; `begin` and `commit` it again to retry. Only one transaction can be open: a second `begin` before `commit`, or `commit` without `begin`, stops the program with an error. The terminal drops a transaction when another starts, when 30 seconds pass without its end, or when the program ends. The collected commands count toward the memory limit below. `commit` sends its `Commit` as a request (section Snapshots), so the result arrives within one frame, about 8 ms in Grey Hack at 120 frames per second; keys the player presses meanwhile reach `poll_input` afterwards through the next snapshot.

### Packed images

`build.pack` in `greybel.json` turns PNG files into upload files: terminal-extension image commands in Greybel's binary form, DEFLATE-compressed (levels 0 to 9), at most 160,000 characters per file. Each entry writes a GreyScript module that lists the upload files and declares the images with [Image.reserve](#IMAGE_RESERVE), so a program uses them like images it created:

```greyscript
// Generated by greybel pack from build.pack "walls.pak"; edit greybel.json instead.
#import gfx from "greybel:canvas"

export const FILES = [
	#envar ASSET_FOLDER + "walls.pak",
	#envar ASSET_FOLDER + "walls.2.pak",
]
export const IMAGES = {
	"art/walls/brick.png": gfx.Image.reserve(100, 64, 64),
	"art/walls/wood.png": gfx.Image.reserve(101, 64, 128),
}
```

The ids come from the entry's `firstImage` in sorted path order; a build refuses entries whose ids overlap. An entry's `lightTables` patterns add light tables, with ids from `firstLightTable` (default 1): a text file of one row of palette indices per level, separated by spaces, or a PNG image as wide as the palette with one row per level, whose colors are looked up in the entry's palette. The module then also exports `LIGHT_TABLES`, each path's table as `gfx.LightTable.reserve(id, levels)`. [greybel.upload](#GREYBEL:UTIL_UPLOAD) reads every file of such a module and prints its lines within the terminal update limit into the open transaction, or else as a transaction of its own whose result it returns; a missing file returns a result whose reason names it, before anything is printed:

```greyscript
#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
#import walls from "art/walls.src"

show_progress = function(event)
	term.replace_line(0, "Loading " + event.name + ": " + floor(event.sent * 100 / event.total) + "%")
end function

greybel.init
print("Loading")
greybel.on("upload", @show_progress)
result = greybel.upload(walls)
greybel.off("upload", @show_progress)
if not result.is_applied then exit("Upload failed: " + result.reason)
view = gfx.Canvas.create(0, 0, 320, 200)
view.blit(walls.IMAGES["art/walls/brick.png"], 0, 0)
view.show
```

Doom 31's 625 pictures (2,300,055 pixels) as `Image.create` commands with pixel strings take 2,317,188 characters. Packed, they take 1,804,786 characters at level 0 (15 files), 301,656 at level 6 (3 files) and 298,883 at level 9 (2 files). In Grey Hack each upload, from the first line to the result, took 0.81 s with `Image.create` and 0.51 s packed at any level, after the program had read the files.

### Events

[greybel.on](#GREYBEL:UTIL_ON) calls a callback with one map per event, in the order they happen, until [greybel.off](#GREYBEL:UTIL_OFF) removes it; an event without callbacks costs one map lookup.

- `"upload"`: after each line `greybel.upload` prints, with `name` (the first upload file's name), `part` and `part_count` (the file and the file count), and `sent` and `total` (characters).
- `"transaction"`: when a transaction's result is read, with `transaction`, `is_applied`, `arrived`, `expected` and `failures`.
- `"wait"`: when the library pauses so a terminal update stays below 160,000 characters, with `characters` (printed since the previous pause) and `seconds`.

## Limits

Canvas buffers, images and light tables of one terminal share 16,777,216 bytes: an image uses 2 bytes per pixel and a light table 2 per entry, as they store palette indices, and a canvas 7 per pixel, for the palette index and shade of its hidden buffer and the color of its shown buffer, plus 8 for each pixel where a translucent color was drawn. A command that would pass the budget fails with `terminal extension: canvas and image buffers would use more than 16777216 bytes`; `Canvas.destroy` frees a canvas. The simulator and the message hook enforce the same budget, and Greybel MCP's `performance` reports the use at the end of a run.

Command lines are printed lines, so they count toward Grey Hack's 160,000 characters per terminal update, described in the GreyScript chapter's `Terminal output` section. An update over that drops its oldest lines, command lines included, and a command line cut at its start shows as text. `greybel:canvas` splits the commands it queues so each update stays below 140,000 characters, waiting between the parts, but the program's own prints in the same update count too: `wait` between large prints and drawing. One command is never split across lines, so an image of more pixels than the limit (about 140,000) has to be uploaded as several images. Greybel MCP's `performance` warns about updates over the limit that contained command lines.

## greybel:admin

`#import admin from "greybel:admin"` gives the `admin` object that sets up and inspects the simulated world: the clock and date, networks and their computers, economy state and actions the game has only in its interface (see "Simulated world administration" in the Tools chapter and the [admin](#ADMIN), [adminNetwork](#ADMINNETWORK) and [adminComputer](#ADMINCOMPUTER) types on [greybel:admin](#GREYBEL:ADMIN)'s page in the Greybel libraries tab). It is `null` when the host turns administration off. Only the simulator has this module: a build, its installer and a run in the game refuse a program that imports it.

```
#import admin from "greybel:admin"

print admin.networks
admin.tick(60)
```
