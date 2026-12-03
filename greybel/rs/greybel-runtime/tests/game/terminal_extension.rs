use super::parity::{decode_png, measure_rows, pixel};
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const REGION_HEIGHT: u32 = 128;

#[test]
fn should_execute_terminal_extension_commands_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
print("available " + greybel.init)
size = term.size
print("size " + (size.width > 0 and size.height > 0))
gfx.palette(["ff0000", "00ff00", "0000ff"])
view = gfx.Canvas.create(320, 120, 4, 4, 2)
view.frame(gfx.encode([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
sprite = gfx.Image.create(2, 1, gfx.encode([1, 2]))
view.blit(sprite, 0, 0)
view.columns(sprite, [[2, 1, 3, 0, 0, 21845, 255], [3, 0, 4, 1, 0, 16384, 255]])
view.show
text = term.text_size
wait(0.1)
clear_screen
print("text " + text.width + "x" + text.height)
print("first")
print("second")
term.replace_line(0, "<color=#ff00ff>SECOND</color>")
print("third")
term.remove_lines(1)
term.scroll_lock(1)
term.scroll_lock(0)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: true,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);

        let samples = [
            ([0, 255, 0, 255], 320, 120),
            ([0, 0, 255, 255], 322, 120),
            ([255, 0, 0, 255], 324, 120),
            ([0, 0, 255, 255], 326, 120),
            ([255, 0, 0, 255], 320, 122),
            ([255, 0, 0, 255], 322, 122),
            ([0, 255, 0, 255], 324, 122),
            ([0, 0, 255, 255], 326, 122),
            ([0, 255, 0, 255], 324, 126),
        ];

        for (color, x, y) in samples {
            assert_eq!(pixel(&image, x, y), color, "canvas pixel {x},{y}");
        }

        let rows: Vec<_> = measure_rows(&image)
            .into_iter()
            .filter(|row| row.left < 100)
            .collect();

        assert_eq!(rows.len(), 3, "third is removed; rows: {rows:?}");
        assert!(
            rows.iter().all(|row| row.top >= REGION_HEIGHT),
            "text starts below the canvas region; rows: {rows:?}"
        );
        assert!(rows[2].color[0] > 200, "replacement is magenta: {rows:?}");
        assert!(rows[2].color[2] > 200, "replacement is magenta: {rows:?}");
        assert!(rows[2].color[1] < 80, "replacement is magenta: {rows:?}");

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(
            output_text.contains(&format!("text {WIDTH}x{}", HEIGHT - REGION_HEIGHT)),
            "text_size is the window minus the region: {output_text}"
        );

        let frames = harness.game_frames.borrow();

        assert!(frames.iter().any(|frame| {
            let image = decode_png(&frame.png.0);
            pixel(&image, 320, 120) == [0, 255, 0, 255]
        }));
    });
}

#[test]
fn should_shade_through_a_light_table_and_recolor_at_a_palette_switch_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
print("available " + greybel.init)
gfx.palette(["ff0000", "800000", "804000", "000000"])
light = gfx.LightTable.create(4, [3, 3, 3, 3, 2, 2, 2, 3, 1, 1, 1, 3, 0, 1, 2, 3])
wall = gfx.Image.create(1, 1, gfx.encode([0]))
view = gfx.Canvas.create(100, 80, 4, 2, 4)
view.shading(light)
view.columns(wall, [[0, 0, 1, 0, 0, 0, 0], [1, 0, 1, 0, 0, 0, 64], [2, 0, 1, 0, 0, 0, 128], [3, 0, 1, 0, 0, 0, 255]])
view.shading(null)
view.blit(wall, 0, 1, 4, 1, 0, 0, 1, 1, 128)
view.show
wait(0.3)
gfx.palette(["0000ff", "800000", "804000", "000000"])
view.show
wait(0.3)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let samples = [
            ([0, 0, 0, 255], 102, 82),
            ([128, 64, 0, 255], 106, 82),
            ([128, 0, 0, 255], 110, 82),
            ([0, 0, 255, 255], 114, 82),
            ([0, 0, 128, 255], 102, 86),
        ];

        for (color, x, y) in samples {
            assert_eq!(pixel(&image, x, y), color, "canvas pixel {x},{y}");
        }
    });
}

#[test]
fn should_draw_spans_and_lines_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
print("available " + greybel.init)
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00", "ff00ff", "ffffff"])
texture = gfx.Image.create(3, 2, gfx.encode([0, 1, 2, 3, 4, 5]))
view = gfx.Canvas.create(100, 80, 5, 8, 4)
view.spans(texture, [[0, 0, 3, -16384, 114688, 65536, 0, 255], [2, 2, 2, 0, 0, 65536, 0, 255]])
view.spans(texture, [[1, 0, 5, 180224, -16384, 65536, -65536, 255], [3, 3, 9, 0, 0, 65536, 0, 255]])
view.lines([[4, 4, 3, 7, 1]])
view.lines([[0, 7, 4, 6, 2], [2, 5, 2, 5, 0]])
view.show
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(output_text.contains("available 1"), "{output_text}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let samples = [
            ([255, 255, 255, 255], 0, 0),
            ([255, 255, 0, 255], 1, 0),
            ([255, 0, 255, 255], 2, 0),
            ([255, 0, 0, 255], 1, 1),
            ([0, 0, 255, 255], 3, 1),
            ([0, 255, 0, 255], 4, 3),
            ([0, 255, 0, 255], 4, 4),
            ([255, 0, 0, 255], 2, 5),
            ([0, 0, 255, 255], 3, 6),
            ([0, 0, 255, 255], 4, 6),
            ([0, 255, 0, 255], 3, 7),
            ([0, 0, 255, 255], 0, 7),
        ];

        for (color, x, y) in samples {
            let screen_x = 100 + x * 4;
            let screen_y = 80 + y * 4;

            assert_eq!(
                pixel(&image, screen_x, screen_y),
                color,
                "canvas pixel {x},{y}"
            );
        }
    });
}

#[test]
fn should_keep_the_program_window_size_and_count_command_prints_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
print("available " + greybel.init)
term.maximize
size = term.size
print("maximized " + (size.width > 640))
term.restore
term.resize(800, 400)
size = term.size
print("resized " + size.width + "x" + size.height)
gfx.palette(["ff0000", "00ff00"])
view = gfx.Canvas.create(0, 0, 8, 8, 4)
for frame in range(1, 10)
	view.fill(0, 0, 8, 8, frame % 2)
	view.show
	wait(0.2)
end for
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: true,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(output_text.contains("maximized 1"), "{output_text}");
        assert!(output_text.contains("resized 800x400"), "{output_text}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);

        assert_eq!((image.width, image.height), (800, 400));

        let frames = harness.game_frames.borrow();
        let counts: Vec<_> = frames
            .iter()
            .filter_map(|frame| frame.print_count)
            .collect();

        assert!(
            counts.windows(2).filter(|pair| pair[1] > pair[0]).count() >= 8,
            "every canvas-only print advances the print count: {counts:?}"
        );
    });
}

#[test]
fn should_measure_terminal_extension_work_and_show_commands_per_update() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
greybel.init
gfx.palette(["ff0000", "00ff00"])
view = gfx.Canvas.create(0, 0, 8, 8, 1)
view.fill(0, 0, 8, 8, 0)
view.show
view.show
wait(0.3)
view.fill(0, 0, 8, 8, 1)
view.show
view.show
view.show
wait(0.3)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let updates: Vec<_> = harness
            .game_layouts
            .borrow()
            .iter()
            .filter(|layout| {
                layout
                    .command_character_count
                    .is_some_and(|count| count > 0)
            })
            .copied()
            .collect();
        let shows: Vec<u32> = updates
            .iter()
            .filter_map(|layout| layout.show_count)
            .collect();
        let times: Vec<u64> = updates
            .iter()
            .filter_map(|layout| layout.extension_microseconds)
            .collect();
        let characters: Vec<u32> = updates
            .iter()
            .filter_map(|layout| layout.command_character_count)
            .collect();

        assert!(updates.len() >= 2, "command updates: {updates:?}");
        assert_eq!(shows.iter().sum::<u32>(), 5, "updates: {updates:?}");
        assert!(shows.iter().any(|&count| count >= 2), "{updates:?}");
        assert_eq!(times.len(), updates.len(), "updates: {updates:?}");
        assert!(times.iter().all(|&time| time > 0), "updates: {updates:?}");
        assert_eq!(characters.len(), updates.len(), "updates: {updates:?}");
        println!("TERMINAL_EXTENSION_US={times:?}");
        println!("TERMINAL_EXTENSION_COMMAND_CHARS={characters:?}");
        println!("TERMINAL_EXTENSION_SHOWS={shows:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_canvas_and_rich_text_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
greybel.init
gfx.palette(["ff0000", "00ff00", "0000ff"])
pixels = []
for i in range(0, 32767)
    pixels.push(i % 3)
end for
view = gfx.Canvas.create(0, 0, 256, 128, 1)
for n in range(1, 10)
    view.frame(pixels)
    view.show
    wait(0.05)
end for
view.destroy
texture = []
for i in range(0, 4095)
    texture.push(i % 3)
end for
wall = gfx.Image.create(64, 64, texture)
columns = []
for x in range(0, 255)
    columns.push([x, 16, 96, x % 64, 0, 43690, 255])
end for
view = gfx.Canvas.create(0, 0, 256, 128, 1)
for n in range(1, 10)
    view.columns(wall, columns)
    view.show
    wait(0.05)
end for
view.destroy
row = "<color=#ff0000>" + "█" * 128 + "</color>"
rows = []
for y in range(0, 63)
    rows.push(row)
end for
rich = rows.join("\n")
for n in range(1, 10)
    print(rich)
    wait(0.05)
end for
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let mut layouts: Vec<u64> = harness
            .game_layouts
            .borrow()
            .iter()
            .filter(|layout| layout.character_count > 5_000)
            .map(|layout| layout.layout_microseconds)
            .collect();

        layouts.sort_unstable();
        assert_eq!(layouts.len(), 10, "rich-text samples: {layouts:?}");
        println!("RICH_TEXT_LAYOUT_US={layouts:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_light_table_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, LIGHT_TABLE_PROGRAM)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let times: Vec<u64> = harness
            .game_layouts
            .borrow()
            .iter()
            .filter(|layout| {
                layout
                    .command_character_count
                    .is_some_and(|count| count > 10_000)
            })
            .filter_map(|layout| layout.extension_microseconds)
            .collect();

        assert_eq!(times.len(), 120, "frame updates: {times:?}");

        // The first 10 frames of each phase warm up.
        for (name, phase) in [("OFF", &times[10..60]), ("ON", &times[70..])] {
            let mut sorted = phase.to_vec();

            sorted.sort_unstable();
            println!("LIGHT_TABLE_{name}_US={phase:?}");
            println!("LIGHT_TABLE_{name}_MEDIAN_US={}", sorted[sorted.len() / 2]);
        }
    });
}

/// A 320 × 168 canvas drawn each frame with 168 floor spans and 320 wall columns, 60 frames with shading off, then 60
/// with a 32-level light table.
const LIGHT_TABLE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
greybel.init
digits = "0123456789abcdef"
colors = []
for i in range(0, 255)
    colors.push(digits[floor(i / 16)] + digits[i % 16] + digits[i % 16] + digits[floor(i / 16)] + "80")
end for
gfx.palette(colors)
texture = []
for i in range(0, 8191)
    texture.push(i % 256)
end for
wall = gfx.Image.create(64, 128, texture)
floor_image = gfx.Image.create(64, 64, texture[:4096])
entries = []
for level in range(0, 31)
    for i in range(0, 255)
        entries.push(floor(i * (level + 1) / 32))
    end for
end for
light = gfx.LightTable.create(32, entries)
spans = []
for y in range(0, 167)
    spans.push([y, 0, 320, 0, y * 65536, 65536, 0, 60 + y])
end for
columns = []
for x in range(0, 319)
    height = 40 + (x * 7) % 120
    columns.push([x, 84 - floor(height / 2), height, x % 64, 0, floor(128 * 65536 / height), 100 + x % 156])
end for
view = gfx.Canvas.create(0, 0, 320, 168, 1)
for phase in [null, light]
    view.shading(phase)
    for n in range(1, 60)
        view.spans(floor_image, spans)
        view.columns(wall, columns)
        view.show
        wait(0.05)
    end for
    wait(0.5)
end for
"#;

const SPAN_AND_LINE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import codec from "greybel:termbase/terminal-extension"
greybel.init
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
view = gfx.Canvas.create(0, 0, 320, 200, 1)
flat = []
for i in range(0, 31999)
    flat.push(i % 4)
end for
texture = gfx.Image.create(320, 100, flat)
spans = []
for y in range(0, 158)
    spans.push([y % 100, 0, 319, 1310720 + y * 4096, -655360 - y * 2048, 65536 - y * 37, -2048 + y, 255])
end for
lines = []
for i in range(0, 299)
    lines.push([i % 320, (i * 17) % 200, (i * 7 + 50) % 320, (i * 11 + 30) % 200, i % 4])
end for
pixels = []
for i in range(0, 63999)
    pixels.push(0)
end for
pixel_text = gfx.encode(pixels)

draw_spans = function()
    for n in range(1, 10)
        view.spans(texture, spans)
        view.show
        wait(0.05)
    end for
end function

draw_blits = function()
    for n in range(1, 10)
        for y in range(0, 99)
            view.blit(texture, 0, y, 320, 1, 0, y, 320, 1)
        end for
        view.show
        wait(0.05)
    end for
end function

draw_lines = function()
    for n in range(1, 10)
        view.lines(lines)
        view.show
        wait(0.05)
    end for
end function

draw_frame = function()
    for n in range(1, 10)
        view.frame(pixels)
        view.show
        wait(0.05)
    end for
end function

encode_spans = function()
    for n in range(1, 10)
        codec.encode_span_batch(1, 2, spans)
    end for
end function

encode_blits = function()
    for n in range(1, 1000)
        codec.encode_blit(1, 2, 10, -20, 64, 64, 0, 0, 64, 64, 12)
    end for
end function

draw_frame_text = function()
    for n in range(1, 10)
        view.frame(pixel_text)
        view.show
        wait(0.05)
    end for
end function

print_texts = function()
    for n in range(1, 10)
        for i in range(1, 20)
            print("frame " + n + " line " + i, 1)
        end for
        wait(0.05)
    end for
end function

poll_keys = function()
    for n in range(1, 10)
        for i in range(1, 20)
            poll_input
        end for
        wait(0.05)
    end for
end function

draw_spans
encode_spans
draw_blits
encode_blits
draw_lines
draw_frame
draw_frame_text
greybel.init
print_texts
poll_keys
"#;

#[test]
#[ignore = "real-game performance measurement"]
fn measure_span_and_line_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = SPAN_AND_LINE_PROGRAM;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let functions = &profiles.last().expect("a game profile").functions;

        for name in [
            "draw_spans",
            "encode_spans",
            "draw_blits",
            "encode_blits",
            "draw_lines",
            "draw_frame",
            "draw_frame_text",
            "print_texts",
            "poll_keys",
        ] {
            let function = functions
                .iter()
                .find(|function| function.name == name)
                .unwrap_or_else(|| panic!("a profile for {name}: {functions:#?}"));

            assert_eq!(function.calls, 1, "{name}");

            let work = function.total_microseconds - function.wait_microseconds;

            println!("{}_US_PER_FRAME={}", name.to_uppercase(), work / 10);
        }
    });
}

/// Microseconds per call of the library's hot paths, the empty loop's time removed, as the median of the samples: a
/// blit, a frame of 159 spans, and `print` and `poll_input` after `greybel.init`; the samples are noisy, so it takes
/// 15.
const HOT_PATH_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import { extension } from "greybel:extension"
greybel.init
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
view = gfx.Canvas.create(0, 0, 320, 200, 1)
texture = gfx.Image.create(64, 64, gfx.encode([1] * 4096))
greybel.flush
spans = []
for y in range(0, 158)
	spans.push([y % 100, 0, 319, 1310720 + y * 4096, -655360 - y * 2048, 65536 - y * 37, -2048 + y, 255])
end for
median = function(samples)
	sorted = samples[:]
	sorted.sort
	return sorted[floor(sorted.len / 2)]
end function
measure_empty = function(count)
	start = time
	for i in range(1, count)
	end for
	return time - start
end function
blits = []
span_frames = []
for sample in range(1, 15)
	empty = measure_empty(5000)
	start = time
	for i in range(1, 5000)
		view.blit(texture, 10, 20, 64, 64, 0, 0, 64, 64, 12)
	end for
	blits.push((time - start - empty) * 1000000 / 5000)
	extension.queue.take_lines
	empty = measure_empty(100)
	start = time
	for i in range(1, 100)
		view.spans(texture, spans)
	end for
	span_frames.push((time - start - empty) * 1000000 / 100)
	extension.queue.take_lines
	wait(0.05)
end for
greybel.init
prints = []
polls = []
for sample in range(1, 15)
	empty = measure_empty(500)
	start = time
	for i in range(1, 500)
		print("line " + i, 1)
	end for
	prints.push((time - start - empty) * 1000000 / 500)
	wait(0.05)
	empty = measure_empty(2000)
	start = time
	for i in range(1, 2000)
		poll_input
	end for
	polls.push((time - start - empty) * 1000000 / 2000)
	wait(0.05)
end for
print("LIBRARY_BLIT_US " + median(blits) + " " + blits.join(","))
print("LIBRARY_SPAN_FRAME_US " + median(span_frames) + " " + span_frames.join(","))
print("LIBRARY_PRINT_US " + median(prints) + " " + prints.join(","))
print("LIBRARY_POLL_INPUT_US " + median(polls) + " " + polls.join(","))
"#;

#[test]
#[ignore = "real-game performance measurement"]
fn measure_library_hot_paths() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, HOT_PATH_PROGRAM)]);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");

        let lines: Vec<&str> = output
            .lines()
            .filter(|line| line.starts_with("LIBRARY_"))
            .collect();

        assert_eq!(lines.len(), 4, "{output}");

        for line in lines {
            println!("{line}");
        }
    });
}
