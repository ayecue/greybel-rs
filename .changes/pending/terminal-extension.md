---
rs/greybel-terminal-extension: minor
rs/greybel-scene-render: minor
rs/greyhack-terminal-video: minor
rs/greybel-library: minor
rs/greybel-documents: minor
rs/greybel-lsp: minor
ts/greybel-vs: minor
ts/greybel-editor-web: minor
rs/greybel-mcp: minor
ts/greybel-api-reference-web: patch
rs/greybel-io: minor
rs/greyscript-intrinsics: minor
rs/greybel-runtime: minor
dotnet/GreyHackMessageHook: minor
ts/greybel-io-web: major
duplex/terminal-text: minor
rs/greyhack-terminal-text: minor
ts/greyhack-terminal-text: minor
rs/greyhack-terminal-web: minor
ts/greyhack-terminal-web: minor
rs/greybel-cli: minor
rs/greybel-bundler: minor
rs/greybel-builder: minor
rs/greybel-project: minor
duplex/io: minor
rs/greybel-io-web: minor
rs/greybel-runtime-client: minor
rs/typecast-termbase-greyscript: minor
duplex/runtime: minor
ts/greybel-runtime: minor
duplex/preview: patch
rs/greyscript-meta: minor
rs/meta-utils: minor
rs/greybel-transpiler: major
rs/greybel-type-analyzer: patch
rs/greybel-api-reference: minor
ts/greyscript-textmate: patch
---
# Terminal extension

- Greybel's terminal extension adds drawing, window and input commands to the simulator and to Grey Hack with the message hook, through the modules `greybel:util`, `greybel:scene` and `greybel:terminal`. `greybel.init` detects the extension with a hidden `Hello` request and returns 1 (0 on a vanilla terminal); with the extension it replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait`, the terminal sends snapshots, and `term.state` reports the window and text sizes, scene memory, failures and truncated output. `greybel.version()` returns the extension version. The modules use Greybel's syntax (`export`, `const`, destructuring, classes and types) and builds turn them into plain GreyScript: `greybel:util` exports `greybel.Transaction` and the type `TransactionResult`, `greybel:scene` the classes `scene.Screen`, `scene.Scene`, `scene.Image`, `scene.Sprite`, `scene.Shape`, `scene.Text`, `scene.Tilemap`, `scene.Camera`, `scene.Level`, `scene.LevelCamera`, `scene.Wall`, `scene.Plane`, `scene.Billboard`, `scene.Background`, `scene.World`, `scene.Space` and `scene.Mesh`, `greybel:terminal` the enum `term.DockSide`, so hover, completion and checks know every field and method.
- `greybel:scene` draws a 2D scene retained by the terminal: `view = scene.Scene.create(x, y, width, height, scale = 1, background = "000000")` creates the terminal's one scene, 1 to 1,024 scene pixels per side at `x`, `y` UI pixels. Its objects are sprites (`add_sprite`), shapes (`add_rectangle`, `add_circle`, `add_polygon`, `add_line`), texts (`add_text`, at most 256 characters) and tile maps (`add_tilemap`); the program creates them once and then sends only changes (`move`, `rotate`, `scale`, `tint`, `set_order`, `hide`, `set_image`, `set_text`, `set_tiles`, `destroy`). `view.camera.move(x, y, zoom)` moves the scene's camera. `view.show` makes the scene's state at that moment visible, once per frame. `scene.Image.create(width, height, pixels)` uploads palette-indexed pixels, which the pixel methods `frame`, `patch`, `fill`, `blit`, `columns`, `spans` and `lines` change. The scene sits in a full-width region docked at the top or bottom of the terminal (`term.dock(term.DockSide.Bottom)`).
- Grey Hack renders scenes with Unity, while the simulator, editors, CLI and MCP use the shared `greybel-scene-render` software renderer. Both implementations apply the same scene commands and limits.
- `greybel:scene` also draws a Doom-style 2.5D level: `level = scene.Level.create(x, y, width, height, scale, background)` creates the terminal's scene as a `Level` with walls (`add_wall`), planes (`add_plane`), billboards (`add_billboard`) and backgrounds (`add_background`) in map coordinates, seen through the perspective camera `level.camera.move(x, y, z, angle, field_of_view)` (30° to 120°). Objects carry a light level from 0 to 255, `level.fade(distance, level)` darkens them with depth and `level.flash(color)` blends a color over the level. New commands `Fade`, `Flash`, `LevelCamera`, `Wall`, `Plane`, `Billboard`, `Background`, `Light`, `PlaceBatch` and `LevelPlaceBatch`. The message hook renders a level with one Unity command buffer into a render texture, and the new crate `greybel-scene-render` draws the same triangles.
- `scene.Space` extends levels with 3D meshes and camera pitch. `Level` and `Space` share the class `World` for positioning, lighting and backgrounds.
- Scene positions, sizes, scales and angles are `f64` values in the program's units, validated alike by the simulator and Grey Hack. The simulator prints numbers as Grey Hack's `str` does, and a compressed batch stores each such field in 8 bytes.
- `view.place(objects)` and `level.place(billboards)` move many objects with one `PlaceBatch` or `LevelPlaceBatch` command, which takes less script work than a `move` each. A `Show` when nothing changed since the previous one reuses the visible frame, which the terminal does not draw again.
- `greybel:terminal` reports the window and text sizes (`term.size`, `term.text_size`), resizes, maximizes, restores, moves and titles the window, removes or replaces printed lines and locks scrolling. A printed line Grey Hack shows as several terminal lines counts as one for `remove_lines` and `replace_line`. In Grey Hack, a size read after a maximize or restore reports the size the window ends at.
- Commands are printed in batches, one line each: `ESC ] gb ;`, a header (the schema minor, the compression and a count), `|`, the batch's numbers, `|`, its strings, then BEL. Compression 1 writes the commands in the binary codec, DEFLATE-compressed (`CommandLine::with_compression(Compression::Deflate { level })`, levels 0 to 9) and packed 15 bits per character. `schemas/terminal-extension` declares the commands and responses; Rust and the message hook decode them with generated code, and the internal modules `greybel:termbase` and `greybel:termbase/terminal-extension`, generated by `typecast-termbase-greyscript`, encode them. A terminal with the extension executes the batch instead of showing it. Requests (`Hello`, `Size`, `TextSize`, `Commit`) are a batch line in a hidden `user_input` prompt, which the terminal responds to in the frame the request arrives; a line without a request gets an `Error` response. A failing command shows as `terminal extension: command <n> (<kind>): <error>` and the remaining commands still run.
- Snapshots carry the extension version, the terminal clock, window and text sizes, dock side, scene memory, truncated-update count, `active_keys`, and the last second's `key_history`, `failures` and `transactions` (at most 64 or 16 entries, with `is_truncated`). The library reads entries past the last `id` and counts unread expired presses (`term.state.missed_press_count`); `greybel.key_history()` returns the unread presses. Pushing ends with the program (when the terminal returns to bash) and at a `user_input` prompt without a request. The message hook debounces pushes (20 ms quiet, at most 100 ms), and a response to a request is followed by a snapshot at once.
- Several keys can be down at once after `greybel.init`. From `Hello` on the message hook records every key from its key-down to its key-up, with the text `poll_input` reports for it, clears them when the terminal loses focus, and sends them in `Snapshot.active_keys` in press order. `greybel:util` adds `greybel.active_keys()` and `greybel.is_key_active(key)`, and `poll_input` returns the oldest unread press, else the latest key down. The simulator, the web editor and MCP `keys` report every key down in io protocol 1.1 `KeyPollResult.active_keys`.
- Snapshots carry key presses as key codes (`TerminalKey` in Rust and the message hook: a `Key` value 0 to 28 for the keys `poll_input` names, such as `LeftArrow`, else the character's UTF-16 code unit) and failed commands as their variant index; the modules turn them back into the texts `poll_input` returns and into command names (`term.state.failures[i].kind`, such as `"blit"` or `"span_batch"`), and the terminal still prints each failure's line.
- All terminal implementations execute scene commands and enforce the same object, triangle and memory limits. MCP `run` can list the commands a program printed, report the buffer use and warn about oversized updates.
- A simulated program's `term.size` follows the editor's terminal window: VS Code's preview and the web editor send the runtime's new `ResizeTerminal` message when their terminal changes size; a program started before the preview measured its terminal gets the measured size (VS Code waits up to 2 s) or the default 1000 × 600. In-game runs size the hook's terminal by `term.resize`, `term.maximize` and `term.restore` for screenshots and frame images.
- VS Code's preview page talks to the extension through the duplex protocol `protocols/preview` on the program output's connection. `greyhack-terminal-web`'s `openTerminal` accepts that transport, its module build imports duplex and the other packages instead of bundling copies, and `TerminalPage.redraw` draws the current screen on request.
- VS Code, the web editor, MCP and the CLI share the terminal text output, including command errors. The runtime and web terminal protocols report the shown text alike.
- The language server reads `greybel:` modules itself and parses them with every syntax feature, whatever the editor or project allows; its request `custom/library-module` returns a module's source. Go to definition opens a module read-only with hovers inside it, in VS Code (as `greybel:<name>.src`) and the web editor; the web editor also opens other project files from a definition.
- `greybel.Transaction.create` in `greybel:util` queues image and scene commands between `begin` and `commit` into the new commands `Begin` and `Commit`; `commit` returns a `TransactionResult` with `transaction`, `is_applied`, `reason`, `arrival_count`, `command_count` and `failures`. Only one transaction can be open. The terminal runs a transaction's commands in one frame once all of them arrived and discards an incomplete transaction or one over the 67,108,864-byte limit; a new `Begin`, 30 s without `Commit` or the program's end discards an open one.
- `greybel.upload(pack)` uploads a generated pack module into the open transaction or a new one. Generated modules reserve scene images, and builds reject overlapping image ids.
- `greybel.on(name, callback)` and `greybel.off(name, callback)` in `greybel:util` add and remove callbacks for the events `"upload"` (`name`, `part`, `part_count`, `progress`, `total`), `"transaction"` (`transaction`, `is_applied`, `arrival_count`, `command_count`, `failures`) and `"wait"` (`characters`, `seconds`).
- The simulator-only module `greybel:admin` replaces `get_greybel_util()` and exposes the admin object when administration is enabled. Builds and in-game runs reject a program that imports it.
- MCP `check` and the language server report no diagnostics located in `greybel:` modules, which users can't fix, even in an open module or with stricter diagnostic levels.
- Images have an optional pivot (`scene.Image.create(width, height, pixels, pivot_x, pivot_y)`, `image.set_pivot(x, y)`); sprites and billboards without a pivot of their own place the image's pivot pixel at their position, and a pivot given at creation wins. `build.pack` reads a PNG's `grAb` chunk into the uploaded image and the generated module; an offset past ±65,536 pixels fails the build.
- A `Level` or `Space` has a screen layer (`level.screen`, a `scene.Screen`) for 2D objects drawn over the view after the flash, in scene pixels, without the camera; `scene.Scene` extends `scene.Screen`. Screen objects count toward the 4,096 objects and their shapes toward the 20,000 triangles, and `level.place` and `space.place` also take them.
- In Grey Hack, the debounced snapshots and `poll_input`'s refresh delay key state by up to 350 ms. A short tap shows only as a press in `key_history`.
- `level.camera.move` takes a last optional `shift` (`LevelCamera` field `shift`): the picture and horizon move that many scene pixels down, within ± the scene's height, without tilting the camera.
- Images and the scene share 67,108,864 bytes per terminal; an image counts 5 bytes per pixel, 1 more once it holds a palette index of 256 or more and 1 more once a shaded drawing drew into it.
- `clear_screen` in the simulator keeps output the terminal already received, such as a commit's commands, and every surface shows it before the clear; prints not sent yet, command lines included, are discarded as in Grey Hack.
- `ShadedImage` uploads an image with its shades and the colors translucent drawing blended into it, which a terminal's rebuilt screen uses; the message hook applies it as the simulator does.
