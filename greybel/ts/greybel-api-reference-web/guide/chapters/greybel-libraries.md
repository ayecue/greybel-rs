# Greybel libraries

Greybel ships GreyScript modules that a program imports by name instead of by path: `greybel:util`, `greybel:terminal` and `greybel:scene`, and `greybel:admin` in the simulator. The first three talk to Greybel's terminal extension, which Greybel's simulator and Grey Hack with Greybel's message hook have. A build copies them into its output like any other `#import`, so the built program runs in any Grey Hack and needs no files in the game.

```
#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import scene from "greybel:scene"
```

The modules are written with Greybel's type syntax, so hover, completion and checks know their functions and types, and the Greybel libraries tab shows them from the same code: [greybel:util](#GREYBEL:UTIL), [greybel:terminal](#GREYBEL:TERMINAL), [greybel:scene](#GREYBEL:SCENE) and [greybel:admin](#GREYBEL:ADMIN). A project that turns off types or classes in `greybel.json` can still import them: the modules are always read with every Greybel syntax feature, and the build removes the annotations.

## Terminal extension

The modules print commands in batches, one line each: `char(27)` + `]gb;`, a header, `|`, every number of the batch as decimal text separated by commas, `|`, the batch's text and pixels, then `char(7)`. Pixels are characters U+4000 to U+BFFF, one per pixel. A terminal with the extension executes the line instead of showing it. A request is such a line in a `user_input` prompt, and the terminal sends the response, a line framed the same way, as that `user_input`'s text. A terminal without the extension shows command lines as text, so a program sends commands only after [greybel.init](#GREYBEL:UTIL_INIT) returned 1.

The simulator and message hook execute the full command set. A command that fails shows as a line naming its position in the batch and its kind, such as `terminal extension: command 3 (sprite): there is no image 7`; the other commands of the batch still run.

## Availability

[greybel.init](#GREYBEL:UTIL_INIT) returns 1 when the terminal has the extension and 0 otherwise. The first call sends a request as a `user_input` prompt: a terminal with the extension responds within one frame (about 8 ms in Grey Hack at 120 frames per second, 17 ms at 60) without showing the prompt; a vanilla terminal shows "Press any key to continue" and `init` returns 0 after the player presses a key. Later calls return the first result without a prompt. Select the renderer once at start:

```
#import greybel from "greybel:util"

draw_with_scene = function()
    print "scene"
end function

draw_with_text = function()
    print "text"
end function

if greybel.init then
    draw_with_scene
else
    draw_with_text
end if
```

With the extension, `init` replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait` with the library's versions, described under Snapshots below.

## greybel:util

- [greybel.init](#GREYBEL:UTIL_INIT)`(): number`: 1 with the terminal extension, else 0; with it, replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait`.
- [greybel.poll_input](#GREYBEL:UTIL_POLL_INPUT)`(): string`: after `greybel.init` it is `poll_input`: the oldest unread key press, else the latest key down, else `""`.
- [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY)`(): list<KeyHistoryEntry>`: the presses `poll_input` didn't return yet, each with its `key` and its `age` in milliseconds; they count as read afterwards.
- [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS)`(): list<string>`: the active keys, the keys down now, oldest press first, such as `["w", "LeftArrow"]`; `[]` without the extension.
- [greybel.is_key_active](#GREYBEL:UTIL_IS_KEY_ACTIVE)`(key: string): number`: 1 when `key` is in `greybel.active_keys`.
- [greybel.flush](#GREYBEL:UTIL_FLUSH)`()`: prints the queued commands as one line, or as several with a short `wait` between them when they pass 140,000 characters.
- [greybel.version](#GREYBEL:UTIL_VERSION)`(): number|null`: the terminal's extension version after `greybel.init`, 0 without the extension.
- [greybel.Transaction](#TRANSACTION): `Transaction.create()`, then `begin()` and `commit()`, which returns a [TransactionResult](#TRANSACTIONRESULT); described under Transactions and uploads below.
- [greybel.upload](#GREYBEL:UTIL_UPLOAD)`(pack): TransactionResult|null`: uploads the images of a `build.pack` entry, given its generated module, into the open transaction or as a transaction of its own.
- [greybel.on](#GREYBEL:UTIL_ON)`(name, callback)` and [greybel.off](#GREYBEL:UTIL_OFF)`(name, callback)`: add and remove a callback for the library's events `"upload"`, `"transaction"` and `"wait"`.

`greybel:terminal` and `greybel:scene` queue their commands in the same queue; programs use their functions and classes rather than building commands.

## greybel:terminal

- [term.state](#GREYBEL:TERMINAL_STATE)`(): TerminalState|null`: after `greybel.init`, the terminal's sizes, dock side, scene memory, failed commands, truncated updates and missed key presses from its newest snapshot, without a request; null without the extension.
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

After [greybel.init](#GREYBEL:UTIL_INIT) returned 1 the terminal writes a snapshot into the program's input whenever something changes and it shows no prompt: a key goes down or up, the window's layout changes, a command fails, a transaction ends or the scene memory changes. Grey Hack's input stores one text, so `poll_input`, which reads input at most every 0.25 s, gets the newest snapshot. A snapshot carries the keys down, the key presses of the last second (each with an `id` and the time it was pressed), the failed commands and transaction results of the last second, the window and text sizes, the dock side, the scene memory and how many terminal updates Grey Hack truncated. The library takes the entries past the last `id` it read, so nothing needs acknowledging; a program that reads no snapshot for over a second misses the presses that expired meanwhile, which `term.state.missed_press_count` counts.

`poll_input` returns every press in order, then the latest key that is still pressed, as Grey Hack does; [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY) returns the unread presses with their age in milliseconds, for programs that time their input. `term.state`, `term.size` and `term.text_size` read the newest snapshot without a request. `user_input` without a request ends the snapshots so the typed line reaches the program, and the library's `user_input` starts them again afterwards.

Grey Hack's terminal tracks one pressed key: a new key replaces it, and releasing that key ends it although another is still down, so a program can't walk and turn at once. After `greybel.init` the terminal tracks every key from its press to its release instead, and a snapshot carries them all; [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS) returns them in press order and [greybel.is_key_active](#GREYBEL:UTIL_IS_KEY_ACTIVE) checks one. Releasing every key needs the terminal's focus: when the window loses it, no key is down. The simulator and the web editor report every key down too; VS Code's terminal and the CLI terminal report no key releases, so there `greybel.active_keys` stays empty and `poll_input` returns presses only.

```greybel
#import greybel from "greybel:util"
greybel.init
while true
	if greybel.is_key_active("w") then walk
	if greybel.is_key_active("LeftArrow") then turn(-1)
	if greybel.is_key_active("RightArrow") then turn(1)
	wait(0.03)
end while
```

Snapshots reach the program late. In Grey Hack the terminal sends a snapshot once 20 ms pass without a further change, at the latest 100 ms after the first change it carries, as each one is a message to the game's server; `poll_input` then refreshes the program's input at most every 250 ms. A change therefore reaches the program up to 100 ms after it happened plus up to 250 ms until the next `poll_input` read, and the same applies to `greybel.active_keys`, `greybel.is_key_active`, `greybel.key_history` and `term.state`. For a game this means:

- a key that stays down shows in steps of up to 250 ms, so movement from `greybel.active_keys` advances in steps unless the game moves smoothly while a key stays down;
- a release shows up to 350 ms late, so a player stops that much after letting go;
- a key down for less than that may never show in `greybel.active_keys`, only as a press in `greybel.key_history`, so a game reads presses (a jump, a shot) from `key_history` and active keys (walking, turning) from `active_keys`.

There is no request that reads the keys every frame: in multiplayer its round trip goes through the server, possibly 100 ms or more, and would block every frame, which is worse than late input.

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

## greybel:scene

A scene is a picture that the terminal draws itself, in a docked, full-width region separate from the text area: a 2D [Scene](#SCENE), a [Level](#LEVEL) seen in perspective as Doom's, or a 3D [Space](#SPACE) (sections Levels and Spaces below). The region's height is the scene's bottom, capped to preserve one 24-pixel text line; `term.dock` selects its side. A terminal has one scene. The terminal stores the scene's objects (sprites of images, shapes, texts and tile maps), so a program creates them once and afterwards sends only what changes, such as one sprite's `move`, and [show](#SCENE_SHOW) makes their current state the visible frame; a `show` after which nothing changed costs the terminal no drawing. In Grey Hack the message hook draws them with Unity, unlit and without smoothing, so pixels stay sharp; the simulator draws the same picture in software.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["101010", "d03030", "30a0d0", "f0f0f0"])
ball = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
view = scene.Scene.create(0, 0, 160, 100, 2, "101010")
player = view.add_sprite(ball, 10, 40)
floor = view.add_rectangle(0, 96, 160, 4, "f0f0f0")
score = view.add_text("SCORE 0", 2, 2, 8)
for frame in range(1, 150)
	player.move(10 + frame, 40)
	if frame % 30 == 0 then score.set_text("SCORE " + frame)
	view.show
	wait(0.03)
end for
view.destroy
```

- [scene.Scene](#SCENE)`.create(x, y, width, height, scale = 1, background = "000000")`: the terminal's scene at `x`, `y` pixels from the region's top left, `width` × `height` scene pixels (1 to 1,024 per side), each drawn as `scale` × `scale` screen pixels (1/256 to 16), filled with the opaque `background`. `x`, `y` and `scale` may have fractions; `width` and `height` are integers, the scene pixels of the texture the scene is drawn into, and a fractional value stops the program with a runtime error. A horizon on a pixel row's edge takes an integer height and a fractional `y`, or the camera's pitch or eye height. A second scene stops the program with an error until [destroy](#SCENE_DESTROY)`()` removes the first, with its objects. [move](#SCENE_MOVE)`(x, y, width, height, scale)` places and sizes it again.
- Objects, the methods of [Screen](#SCREEN), which a Scene extends: [add_sprite](#SCREEN_ADD_SPRITE)`(image, x, y, source, pivot_x, pivot_y)` shows an image or an area `[sx, sy, sw, sh]` of it with pixel `pivot_x`, `pivot_y` of the area at `x`, `y`, without them its image's pivot (below), else the area's top left; [add_rectangle](#SCREEN_ADD_RECTANGLE), [add_circle](#SCREEN_ADD_CIRCLE) (32 points), [add_polygon](#SCREEN_ADD_POLYGON) (3 to 64 points, convex) and [add_line](#SCREEN_ADD_LINE) draw shapes filled with one color and, with an `outline_width`, outlined inside their edge; [add_text](#SCREEN_ADD_TEXT)`(text, x, y, size, color)` writes up to 256 characters in the terminal's font, 4 to 128 pixels high, markup shown as typed; [add_tilemap](#SCREEN_ADD_TILEMAP)`(image, tile_width, tile_height, columns, rows, tiles, x, y)` draws a grid of tiles from an atlas image, tile `n` being the `n`th tile of the image row by row and 0 nothing.
- Each object ([SceneObject](#SCENEOBJECT)) has [move](#SCENEOBJECT_MOVE)`(x, y)`, [rotate](#SCENEOBJECT_ROTATE)`(degrees)` (clockwise, around its origin), [scale](#SCENEOBJECT_SCALE)`(scale_x, scale_y)` (1/256 to 64, negative to mirror), [tint](#SCENEOBJECT_TINT)`(color)` (multiplies its colors: `"ffffff80"` fades it to half, `"808080"` darkens it), [set_order](#SCENEOBJECT_SET_ORDER)`(order)` (higher orders are drawn over lower ones, then later objects over earlier ones), [hide](#SCENEOBJECT_HIDE)`(is_hidden = 1)` and [destroy](#SCENEOBJECT_DESTROY)`()`. Each call sends only that change. [Sprite.set_image](#SPRITE_SET_IMAGE) shows another image area, such as an animation's next frame; [Text.set_text](#TEXT_SET_TEXT) and [Tilemap.set_tiles](#TILEMAP_SET_TILES) replace text and tiles.
- [Screen.place](#SCREEN_PLACE)`(objects)` moves and turns many objects with one command, from their `x`, `y` and `rotation` fields: set the fields of the objects that changed, then place them. In Grey Hack it cost 1.7 ms of script work for 50 sprites against 3.3 ms for 50 `move` calls, and 4.7 ms against 11.2 ms for 200; most of the cost is GreyScript's work per object, about 3 µs per operation.
- [Camera.move](#CAMERA_MOVE)`(x, y, zoom)`: `view.camera` shows scene point `x`, `y` at the scene's center, magnified `zoom` times; it starts at the scene's center at zoom 1, so scene coordinates are pixels from the top left until it moves.
- [scene.palette](#GREYBEL:SCENE_PALETTE)`(colors)`: up to 4,096 colors as `"rrggbb"` or `"rrggbbaa"`; alpha `00` is transparent. Images store palette indices, so a new palette recolors every image at the next `show`, as a VGA palette switch or Doom's pain and pickup flashes do. Shapes, texts, tints and the background take colors as strings instead.
- [scene.Image](#IMAGE)`.create(width, height, pixels, pivot_x, pivot_y)`: uploads palette-indexed pixels once, such as a texture, a sprite sheet or a tile atlas, 1 to 1,024 pixels per side, with the fields `id`, `width` and `height`. Pixels are a list of color indices, row by row, or the string [scene.encode](#GREYBEL:SCENE_ENCODE) makes of such a list, one character per pixel, which is cheaper to store and send again. [Image.reserve](#IMAGE_RESERVE)`(id, width, height, pivot_x, pivot_y)` declares an image that `greybel.upload` sends, as `build.pack` modules do. An image that objects show can't be destroyed or replaced by one of another size.
- An image's pivot, `pivot_x`, `pivot_y` of `create` or `reserve` or set by [set_pivot](#IMAGE_SET_PIVOT)`(x, y)`, is an image pixel from its top left, as a Doom sprite's offset. Sprites and billboards created without a pivot of their own place that pixel at their position, also after `set_image` to another image and after `set_pivot`, so the frames of a monster each stand on its feet although their sizes differ; a pivot given to `add_sprite` or `add_billboard` wins and stays the same pixel of the shown area. Without an image pivot a sprite turns around its area's top left and a billboard stands on its area's bottom center.

Positions and sizes are scene pixels and may have fractions, and angles degrees: the command lines carry the numbers as GreyScript's `str` prints them (`12.5`, `0.333333`, `1.000000E-07`, at most six decimals), and the terminal reads each as the nearest double, so the library sends an object's fields without converting them. Objects are drawn without smoothing: a scene pixel whose center is inside an object takes its color, and a sprite pixel is the image pixel under that center.

### Drawing into images

An image's pixel methods change it inside the terminal, and every sprite that shows it shows the change at the next `show`. A program that draws its own picture, such as a raycaster, draws into an image shown by a sprite as large as the scene:

```greyscript
screen = scene.Image.create(320, 200, scene.encode([0] * 64000))
view = scene.Scene.create(0, 0, 320, 200, 2)
view.add_sprite(screen, 0, 0)
screen.fill(0, 0, 320, 100, 2)
screen.columns(wall, columns)
view.show
```

- [frame](#IMAGE_FRAME)`(pixels)` replaces every pixel; [patch](#IMAGE_PATCH)`(x, y, width, height, pixels)` replaces a rectangle; [fill](#IMAGE_FILL)`(x, y, width, height, color)` fills one.
- [blit](#IMAGE_BLIT)`(source, x, y, width, height, sx, sy, sw, sh, shade = 255)`: draws an area of another image scaled into this one, its colors multiplied by `shade` / 255, skipping transparent pixels. Without a size it draws the entire source at its own size.
- [columns](#IMAGE_COLUMNS)`(source, columns)`: draws vertical strips of another image in one command, each an [ImageColumn](#IMAGECOLUMN) `[x, top, height, source_x, v, dv, shade]`, such as a raycaster's walls. As Doom's `R_DrawColumn`, a strip starts at source row `v` and steps `dv` rows per pixel, both in 1/65536 source pixels, and rows wrap at the source's height, so a clipped wall piece starts at its first visible row and a texture repeats down a tall wall without rolled copies. `v = 0` and `dv = floor(source.height * 65536 / height)` stretch the source column over the strip.
- [spans](#IMAGE_SPANS)`(source, spans)`: draws affine horizontal spans in one command, each an [ImageSpan](#IMAGESPAN) `[y, x1, x2, u, v, du, dv, shade]` with `u`, `v`, `du` and `dv` in 1/65,536 source pixels (65,536 is one pixel). It draws pixels `x1` through `x2 - 1`, clipped to the image, sampling at `u + du * (x - x1)`, `v + dv * (x - x1)`. Each coordinate wraps modulo the source size, including negative values, then floors to select the texel. Transparent texels are skipped and `shade` applies as for `blit`.
- [lines](#IMAGE_LINES)`(lines)`: draws palette-colored lines in one command, each an [ImageLine](#IMAGELINE) `[x0, y0, x1, y1, color]`. Bresenham includes both endpoints and clipping retains only image pixels.

`shade` darkens by multiplying, as an object's tint does, so dark colors only darken. A palette color with alpha between `01` and `fe` still blends over what is drawn; that pixel stores the blended color instead of an index, so a later palette change does not recolor it. `fill`, `frame`, `patch` and `lines` draw unshaded.

Images and objects get their ids from the library, from 1 up. A new object takes the id of a destroyed one first; a method of a destroyed object, or of an object whose scene was destroyed, stops the program with `Runtime error: scene object 3 was destroyed`. `Image.create` skips the ids `Image.reserve` declared; a second image with a declared id stops the program with an error that names both.

The commands are queued and printed together, so a frame is one line: `show`, `destroy`, `greybel.flush`, any `greybel:terminal` command and every request print the queue.

Pass pixels as a `scene.encode` string and encode an image once: in Grey Hack a full 320 × 200 `frame` took about 3 ms of script work from a `scene.encode` string and 290 ms from a list of 64,000 indices. `spans` removes the need to prebuild rotated texture rows for Doom-style floors and ceilings, and `lines` removes GreyScript's per-pixel line loop and the full pixel string.

### Levels

A [Level](#LEVEL) is the terminal's scene in 2.5D, as Doom's levels: walls, floors and ceilings, billboards and backgrounds in a world seen through a perspective camera. `x` and `y` are map coordinates, `y` growing downward as on a map seen from above, `z` is up, all in world units; angles are degrees, clockwise on the map from +x.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "a03020", "c8c0b0", "3a8a3a", "1f5a2a", "3050d0", "90b8e8"])
bricks = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
grass = scene.Image.create(2, 2, scene.encode([3, 4, 4, 3]))
sky = scene.Image.create(4, 2, scene.encode([6, 6, 6, 6, 6, 6, 6, 6]))
imp = scene.Image.create(2, 4, scene.encode([0, 5, 5, 5, 5, 5, 5, 0]))
level = scene.Level.create(0, 0, 160, 100, 2)
level.add_background(sky, 256)
for side in [[0, -64, 256, -64], [256, -64, 256, 64], [256, 64, 0, 64]]
	level.add_wall(side[0], side[1], side[2], side[3], 0, 96, bricks)
end for
level.add_plane([[0, -64], [256, -64], [256, 64], [0, 64]], 0, grass)
monsters = [level.add_billboard(imp, 200, -20, 0, 8), level.add_billboard(imp, 160, 30, 0, 8)]
level.fade(512, 32)
for frame in range(1, 120)
	level.camera.move(16 + frame, 0, 41, frame % 60 - 30)
	for monster in monsters
		monster.x -= 0.5
	end for
	level.place(monsters)
	level.show
	wait(0.03)
end for
```

- [scene.Level](#LEVEL)`.create(x, y, width, height, scale = 1, background = "000000")` creates the terminal's scene as [Scene](#SCENE)`.create` does, fractional `x`, `y` and `scale` and integer `width` and `height` included; [move](#WORLD_MOVE), [show](#WORLD_SHOW) and [destroy](#WORLD_DESTROY) work alike. A level takes the objects below and, in its screen layer (section Screen layer below), a Scene's 2D objects; a Scene takes no level objects: a command of the other kind fails, such as `terminal extension: command 3 (wall): wall needs a level or space scene; the scene is flat`.
- [LevelCamera.move](#LEVELCAMERA_MOVE)`(x, y, z, angle, field_of_view, pitch)`: `level.camera` puts the eye at map point `x`, `y` at height `z`, facing `angle`, looking `pitch` degrees up (-85 to 85, 0 to start), seeing `field_of_view` degrees (30 to 120, 90 to start) across the level's width; both stay as they are when omitted or `null`. Backgrounds move with the horizon as the camera looks up or down. It sees from 1 to 131,072 world units ahead.
- [add_wall](#WORLD_ADD_WALL)`(x0, y0, x1, y1, bottom, top, image, u, v, light)`: a vertical quad between two map points, seen from both sides. Its image repeats, one texel per world unit: texel column `u` is at `x0`, `y0` and texel row `v` at the top.
- [add_plane](#WORLD_ADD_PLANE)`(points, z, image, u, v, light)`: a floor or ceiling, a convex polygon of 3 to 64 map points at height `z`, its image repeated along the map's axes with texel `u`, `v` at map point 0, 0.
- [add_billboard](#WORLD_ADD_BILLBOARD)`(image, x, y, z, scale, source, pivot_x, pivot_y, light)`: an image area standing at a point and facing the camera, `scale` world units per texel, its pivot (unless given, its image's pivot, else the area's bottom center) at `x`, `y`, `z`. A [Billboard](#BILLBOARD) has [move](#BILLBOARD_MOVE), [scale](#BILLBOARD_SCALE), [tint](#BILLBOARD_TINT) (`"ffffff80"` makes a ghost) and [set_image](#BILLBOARD_SET_IMAGE); [Level.place](#WORLD_PLACE)`(objects)` moves many with one command from their `x`, `y` and `z` fields, and screen objects in the same call from theirs.
- [add_background](#WORLD_ADD_BACKGROUND)`(image, turn_width, top)`: an image behind everything, one texel per scene pixel, repeated across the level's width and panning with the camera's angle, `turn_width` texels per turn, as Doom's sky.
- Light: walls, planes and billboards have a light level from 0 (black) to 255 (the image's colors), set when added or by [light](#LITOBJECT_LIGHT)`(level)`. [fade](#WORLD_FADE)`(distance, level)` darkens them with their depth, the distance along the camera's direction, linearly to `level` / 255 of their light at `distance` world units and beyond, as Doom's diminishing light. [flash](#WORLD_FLASH)`(color)` blends a color over the entire level, as Doom's damage and pickup flashes; `"00000000"` ends it.
- Every object has [hide](#LEVELOBJECT_HIDE) and [destroy](#LEVELOBJECT_DESTROY).

The terminal draws the backgrounds first, then walls and planes opaque and depth-tested (their images' alpha is ignored), then billboards from the farthest to the nearest, blended by their alpha and hidden behind nearer walls, then the flash, then the screen layer. Light is a gray level computed at each corner: Grey Hack draws walls and planes a second time in black with an alpha of 1 - light, so a fade splits walls into segments and each triangle of a plane into smaller triangles no longer than an eighth of its distance, which count toward the triangle limit. A billboard's light is computed at its position.

The message hook merges the walls and planes of each image into one mesh, built again only when one of them changes, so a level costs two draws per image rather than two per wall. In Grey Hack, a Doom-style level of 200 walls, 40 floors and 20 billboards took 1.3 ms of script work per frame to move the camera, place the billboards and show (1.6 ms when the library converted positions to 1/256 units itself), and 1.5 ms of the message hook's work to apply the commands and draw the level (4.6 ms before the merge), against Doom 32's 48 to 62 ms frames drawn with image methods.

### Spaces

A [Space](#SPACE) is the terminal's scene in 3D: a level's walls, planes, billboards and backgrounds, and meshes, 3D models of triangles that move and turn freely. `scene.Space.create` takes the arguments of `scene.Level.create`, and every method and camera of a level works the same in a space; a level doesn't take meshes.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "c03020", "f0f0f0", "3050d0", "f0d040", "3a8a3a", "1f5a2a"])
crate = scene.Image.create(2, 2, scene.encode([1, 2, 3, 4]))
grass = scene.Image.create(2, 2, scene.encode([5, 6, 6, 5]))
space = scene.Space.create(0, 0, 160, 100, 2)
space.add_plane([[-128, -128], [128, -128], [128, 128], [-128, 128]], 0, grass)
// A cube of 6 faces, each showing the entire 2 × 2 image: [x, y, z, u, v] per corner, 16 units wide.
faces = [[[1, -1, 1], [1, 1, 1], [1, 1, -1], [1, -1, -1]], [[-1, 1, 1], [-1, -1, 1], [-1, -1, -1], [-1, 1, -1]], [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]], [[1, 1, 1], [-1, 1, 1], [-1, 1, -1], [1, 1, -1]], [[-1, -1, 1], [-1, 1, 1], [1, 1, 1], [1, -1, 1]], [[-1, 1, -1], [-1, -1, -1], [1, -1, -1], [1, 1, -1]]]
texels = [[0, 0], [2, 0], [2, 2], [0, 2]]
vertices = []
triangles = []
for face in faces
	start = vertices.len
	for corner in range(0, 3)
		vertices.push([face[corner][0] * 8, face[corner][1] * 8, face[corner][2] * 8, texels[corner][0], texels[corner][1]])
	end for
	triangles.push([start, start + 1, start + 2])
	triangles.push([start, start + 2, start + 3])
end for
box = space.add_mesh(vertices, triangles, crate, 64, 0, 16)
space.camera.move(0, 0, 40, 0, null, -20)
for frame in range(1, 120)
	box.yaw = frame * 3
	box.pitch = frame * 2
	space.place([box])
	space.show
	wait(0.03)
end for
```

- [add_mesh](#SPACE_ADD_MESH)`(vertices, triangles, image, x, y, z, yaw, pitch, roll, scale, light)`: `triangles` (`[a, b, c]`, indices of `vertices` from 0) of 3 to 65,536 `vertices` (`[x, y, z, u, v]`: the mesh's own coordinates in world units and its texel), showing `image` repeated, seen from both sides. Its own coordinates are scaled by `scale`, turned by `roll` around its x axis, then `pitch` (nose up), then `yaw` (clockwise on the map), all in degrees, and moved to map point `x`, `y` at height `z`.
- A [Mesh](#MESH) has [move](#MESH_MOVE)`(x, y, z)`, [turn](#MESH_TURN)`(yaw, pitch, roll)`, [light](#LITOBJECT_LIGHT), [hide](#LEVELOBJECT_HIDE) and [destroy](#LEVELOBJECT_DESTROY); [Space.place](#SPACE_PLACE)`(objects)` moves and turns many billboards, meshes and screen objects from their fields `x`, `y`, `z`, `yaw`, `pitch` and `roll` (screen objects `x`, `y` and `rotation`), with one command per kind. To change a mesh's triangles, image or scale, destroy it and add another.
- Meshes are drawn and lit as walls and planes are: opaque and depth-tested, darkened by their light and the fade at each vertex, which a fade doesn't split. Each triangle counts toward the 20,000, and each vertex uses 20 bytes and each triangle 12 of the 16,777,216.

### Screen layer

A level or space is one scene, of one kind, but it has a screen layer: `level.screen`, a [Screen](#SCREEN) with the 2D methods of a Scene (`add_sprite`, `add_rectangle`, `add_circle`, `add_polygon`, `add_line`, `add_text`, `add_tilemap` and `place`). Its sprites, shapes, texts and tile maps are drawn over the view after the flash, in scene pixels and in their order, without the camera: x 0, y 0 is the level's top left. A status bar, a weapon, messages or an automap need no projection math, and the flash doesn't tint them.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "a03020", "c8c0b0", "404040", "f0d040"])
bricks = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
gun = scene.Image.create(4, 6, scene.encode([0, 3, 3, 0] * 6), 2, 6)
level = scene.Level.create(0, 0, 160, 100, 2)
level.add_wall(128, -64, 128, 64, 0, 96, bricks)
bar = level.screen.add_rectangle(0, 88, 160, 12, "404040")
health = level.screen.add_text("100%", 4, 90, 8, "f0d040")
weapon = level.screen.add_sprite(gun, 80, 88)
weapon.set_order(1)
for frame in range(1, 60)
	level.camera.move(frame, 0, 41, 0)
	weapon.y = 88 + frame % 4
	level.place([weapon])
	if frame % 20 == 0 then health.set_text((100 - frame) + "%")
	level.show
	wait(0.03)
end for
```

Screen objects count toward the 4,096 objects and their triangles toward the 20,000 as a Scene's do. A 2D object command (`move`, `rotate`, `set_order`, a place batch) on a level object fails, such as `terminal extension: command 5 (place): object 1 isn't a 2D object`; `scale` and `tint` take billboards and 2D objects. `level.destroy` destroys the screen and its objects too.

The message hook draws the screen layer with a second camera render into the level's texture, which costs a fixed amount per frame. In Grey Hack, the Doom-style level of 40 rooms with a status bar of 9 screen sprites (a bar, 6 digits, a face and a weapon), 2 digits changing and the weapon moving every frame, took 0.8 ms of script work and 3.0 ms of the message hook's work per frame; the same pictures as billboards placed in front of the moving camera took 1.4 ms of script work, for their positions, and 2.2 ms of the hook's; the level alone 1.9 ms of the hook's.

## Transactions and uploads

A command line that Grey Hack drops or cuts (see Limits below) is lost without an error. For commands that belong together, such as a level's palette and textures, a [greybel.Transaction](#TRANSACTION) reports whether all of them arrived and ran:

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

level = {"palette": ["000000", "ffffff"], "pictures": [[2, 2, scene.encode([0, 1, 1, 0])]]}
if not greybel.init then exit("This program needs Greybel's terminal extension.")
transaction = greybel.Transaction.create
for attempt in range(1, 3)
	transaction.begin
	scene.palette(level.palette)
	textures = []
	for picture in level.pictures
		textures.push(scene.Image.create(picture[0], picture[1], picture[2]))
	end for
	result = transaction.commit
	if result.is_applied then break
end for
if not result.is_applied then exit("Level upload failed: " + result.reason)
```

`begin` prints the queued commands and opens the transaction; the terminal collects the scene and image commands queued until `commit` (`scene.palette`, every `Image` method, `Scene.create` and every scene, camera and object method) and runs them in order in one frame once every one of them arrived; if any is missing, it runs none. The `greybel:terminal` commands and the requests (`term.size`, `term.text_size`) run at once, also inside the transaction, and don't count, so a program can update a progress line with `term.replace_line` while its images wait for the commit. `commit` returns a [TransactionResult](#TRANSACTIONRESULT):

- `is_applied`: 1 when every command arrived and ran.
- `reason`: empty when applied; else `incomplete: <arrival_count> of <command_count> commands arrived`, `the transaction's commands would use more than 16777216 bytes`, `no Commit within 30 s`, `the terminal sent <message>` when it rejected the request, or `the terminal extension is unavailable` (the commands were still queued, so a fallback renderer can branch on it).
- `arrival_count` and `command_count`: the commands the terminal received and the commands the transaction counted.
- `failures`: the commands that failed while running, such as a sprite of a missing image, as maps with `kind`. They don't undo the others.

A transaction never retries; `begin` and `commit` it again to retry. Only one transaction can be open: a second `begin` before `commit`, or `commit` without `begin`, stops the program with an error. The terminal drops a transaction when another starts, when 30 seconds pass without its end, or when the program ends. The collected commands count toward the memory limit below. `commit` sends its `Commit` as a request (section Snapshots), so the result arrives within one frame, about 8 ms in Grey Hack at 120 frames per second; keys the player presses meanwhile reach `poll_input` afterwards through the next snapshot.

### Packed images

`build.pack` in `greybel.json` turns PNG files into upload files: terminal-extension image commands in Greybel's binary form, DEFLATE-compressed (levels 0 to 9), at most 160,000 characters per file. Each entry writes a GreyScript module that lists the upload files and declares the images with [Image.reserve](#IMAGE_RESERVE), so a program uses them like images it created:

```greyscript
// Generated by greybel pack from build.pack "walls.pak"; edit greybel.json instead.
#import scene from "greybel:scene"

export const FILES = [
	#envar ASSET_FOLDER + "walls.pak",
	#envar ASSET_FOLDER + "walls.2.pak",
]
export const IMAGES = {
	"art/walls/brick.png": scene.Image.reserve(100, 64, 64),
	"art/walls/wood.png": scene.Image.reserve(101, 64, 128),
}
```

The ids come from the entry's `firstImage` in sorted path order; a build refuses entries whose ids overlap and PNG files over 1,024 pixels per side. A PNG with a `grAb` chunk, ZDoom's sprite offset as SLADE writes it (two big-endian 32-bit integers, x then y), gives its image that pivot, in the upload and in the module: `scene.Image.reserve(102, 41, 57, 19, 52)`; a PNG without one has no pivot. [greybel.upload](#GREYBEL:UTIL_UPLOAD) reads every file of such a module and prints its lines within the terminal update limit into the open transaction, or else as a transaction of its own whose result it returns; a missing file returns a result whose reason names it, before anything is printed:

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
#import walls from "art/walls.src"

show_progress = function(event)
	term.replace_line(0, "Loading " + event.name + ": " + floor(event.progress * 100 / event.total) + "%")
end function

greybel.init
print("Loading")
greybel.on("upload", @show_progress)
result = greybel.upload(walls)
greybel.off("upload", @show_progress)
if not result.is_applied then exit("Upload failed: " + result.reason)
view = scene.Scene.create(0, 0, 320, 200)
view.add_sprite(walls.IMAGES["art/walls/brick.png"], 0, 0)
view.show
```

Doom 31's 625 pictures (2,300,055 pixels) as `Image.create` commands with pixel strings take 2,317,188 characters. Packed, they take 1,804,786 characters at level 0 (15 files), 301,656 at level 6 (3 files) and 298,883 at level 9 (2 files). In Grey Hack each upload, from the first line to the result, took 0.81 s with `Image.create` and 0.51 s packed at any level, after the program had read the files.

### Events

[greybel.on](#GREYBEL:UTIL_ON) calls a callback with one map per event, in the order they happen, until [greybel.off](#GREYBEL:UTIL_OFF) removes it; an event without callbacks costs one map lookup.

- `"upload"`: after each line `greybel.upload` prints, with `name` (the first upload file's name), `part` and `part_count` (the file and the file count), and `progress` and `total` (characters).
- `"transaction"`: when a transaction's result is read, with `transaction`, `is_applied`, `arrival_count`, `command_count` and `failures`.
- `"wait"`: when the library pauses so a terminal update stays below 160,000 characters, with `characters` (printed since the previous pause) and `seconds`.

## Limits

The images and the scene of one terminal share 16,777,216 bytes: an image uses 7 bytes per pixel, for its palette index, its shade and its color in the texture the game draws, plus 8 for each pixel where a translucent color was drawn; the scene 4 per scene pixel, for its texture, a tile map 2 per tile, and a mesh 20 per vertex and 12 per triangle. A command that would pass the budget fails with `terminal extension: images and the scene would use more than 16777216 bytes`; `Image.destroy` frees an image. A scene has at most 4,096 objects, a level's screen objects included, and 20,000 triangles (a rectangle 2, a circle 30, a polygon of n points n - 2, a line 2, and an outline 2 per side; a wall 2 per segment, a plane the triangles of its split polygon, a mesh its triangles, a billboard and a background 2). Positions and sizes are limited to ±65,536 scene pixels or world units; a `fade` that would split the level past the triangle limit fails. A command over a limit fails with its failure line and changes nothing. The simulator and the message hook enforce the same limits, and Greybel MCP's `performance` reports the memory use at the end of a run.

Command lines are printed lines, so they count toward Grey Hack's 160,000 characters per terminal update, described in the GreyScript chapter's `Terminal output` section. An update over that drops its oldest lines, command lines included, and a command line cut at its start shows as text. `greybel:scene` splits the commands it queues so each update stays below 140,000 characters, waiting between the parts, but the program's own prints in the same update count too: `wait` between large prints and drawing. One command is never split across lines, so an image of more pixels than the limit (about 140,000) has to be uploaded as several images. Greybel MCP's `performance` warns about updates over the limit that contained command lines.

## greybel:admin

`#import admin from "greybel:admin"` gives the `admin` object that sets up and inspects the simulated world: the clock and date, networks and their computers, economy state and actions the game has only in its interface (see "Simulated world administration" in the Tools chapter and the [admin](#ADMIN), [adminNetwork](#ADMINNETWORK) and [adminComputer](#ADMINCOMPUTER) types on [greybel:admin](#GREYBEL:ADMIN)'s page in the Greybel libraries tab). It is `null` when the host turns administration off. Only the simulator has this module: a build, its installer and a run in the game refuse a program that imports it.

```
#import admin from "greybel:admin"

print admin.networks
admin.tick(60)
```
