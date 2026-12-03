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
print("available " + greybel.is_available)
size = term.size
print("size " + (size.width > 0 and size.height > 0))
gfx.palette(["ff0000", "00ff00", "0000ff"])
gfx.canvas(7, 320, 120, 4, 4, 2)
gfx.frame(7, gfx.encode([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
gfx.image(2, 2, 1, gfx.encode([1, 2]))
gfx.blit(7, 2, 0, 0, 2, 1, 0, 0, 2, 1)
gfx.columns(7, 2, [[2, 1, 3, 0, 255], [3, 0, 4, 1, 255]])
gfx.present(7)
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
fn should_draw_spans_and_lines_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
print("available " + greybel.is_available)
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00", "ff00ff", "ffffff"])
gfx.image(2, 3, 2, gfx.encode([0, 1, 2, 3, 4, 5]))
gfx.canvas(9, 100, 80, 5, 8, 4)
gfx.spans(9, 2, [[0, 0, 3, -16384, 114688, 65536, 0, 255], [2, 2, 2, 0, 0, 65536, 0, 255]])
gfx.spans(9, 2, [[1, 0, 5, 180224, -16384, 65536, -65536, 255], [3, 3, 9, 0, 0, 65536, 0, 255]])
gfx.lines(9, [[4, 4, 3, 7, 1]])
gfx.lines(9, [[0, 7, 4, 6, 2], [2, 5, 2, 5, 0]])
gfx.present(9)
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
print("available " + greybel.is_available)
term.maximize
size = term.size
print("maximized " + (size.width > 640))
term.restore
term.resize(800, 400)
size = term.size
print("resized " + size.width + "x" + size.height)
gfx.palette(["ff0000", "00ff00"])
gfx.canvas(1, 0, 0, 8, 8, 4)
for frame in range(1, 10)
	gfx.fill(1, 0, 0, 8, 8, frame % 2)
	gfx.present(1)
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
fn should_measure_terminal_extension_work_and_present_commands_per_update() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
greybel.is_available
gfx.palette(["ff0000", "00ff00"])
gfx.canvas(11, 0, 0, 8, 8, 1)
gfx.fill(11, 0, 0, 8, 8, 0)
gfx.present(11)
gfx.present(11)
wait(0.3)
gfx.fill(11, 0, 0, 8, 8, 1)
gfx.present(11)
gfx.present(11)
gfx.present(11)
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
        let presents: Vec<u32> = updates
            .iter()
            .filter_map(|layout| layout.present_count)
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
        assert_eq!(presents.iter().sum::<u32>(), 5, "updates: {updates:?}");
        assert!(presents.iter().any(|&count| count >= 2), "{updates:?}");
        assert_eq!(times.len(), updates.len(), "updates: {updates:?}");
        assert!(times.iter().all(|&time| time > 0), "updates: {updates:?}");
        assert_eq!(characters.len(), updates.len(), "updates: {updates:?}");
        println!("TERMINAL_EXTENSION_US={times:?}");
        println!("TERMINAL_EXTENSION_COMMAND_CHARS={characters:?}");
        println!("TERMINAL_EXTENSION_PRESENTS={presents:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_canvas_and_rich_text_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
greybel.is_available
gfx.palette(["ff0000", "00ff00", "0000ff"])
pixels = []
for i in range(0, 32767)
    pixels.push(i % 3)
end for
gfx.canvas(1, 0, 0, 256, 128, 1)
for n in range(1, 10)
    gfx.frame(1, pixels)
    gfx.present(1)
    wait(0.05)
end for
gfx.destroy(1)
texture = []
for i in range(0, 4095)
    texture.push(i % 3)
end for
gfx.image(2, 64, 64, texture)
columns = []
for x in range(0, 255)
    columns.push([x, 16, 96, x % 64, 255])
end for
gfx.canvas(2, 0, 0, 256, 128, 1)
for n in range(1, 10)
    gfx.columns(2, 2, columns)
    gfx.present(2)
    wait(0.05)
end for
gfx.destroy(2)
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

const SPAN_AND_LINE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import codec from "greybel:termbase/terminal-extension"
greybel.is_available
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
gfx.canvas(1, 0, 0, 320, 200, 1)
flat = []
for i in range(0, 31999)
    flat.push(i % 4)
end for
gfx.image(2, 320, 100, flat)
spans = []
for y in range(0, 99)
    spans.push([y, 0, 320, 0, y * 65536, 65536, 0, 255])
end for
lines = []
for i in range(0, 299)
    lines.push([i % 320, (i * 17) % 200, (i * 7 + 50) % 320, (i * 11 + 30) % 200, i % 4])
end for
pixels = []
for i in range(0, 63999)
    pixels.push(0)
end for
span_texts = []
for span in spans
    text = ""
    for value in span[:7]
        text = text + codec.int(value)
    end for
    span_texts.push(text + codec.uint(span[7]))
end for
line_texts = []
for line in lines
    line_texts.push(codec.int(line[0]) + codec.int(line[1]) + codec.int(line[2]) + codec.int(line[3]) + codec.uint(line[4]))
end for
pixel_text = gfx.encode(pixels)

draw_spans = function()
    for n in range(1, 10)
        gfx.spans(1, 2, spans)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_blits = function()
    for n in range(1, 10)
        for y in range(0, 99)
            gfx.blit(1, 2, 0, y, 320, 1, 0, y, 320, 1)
        end for
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_lines = function()
    for n in range(1, 10)
        gfx.lines(1, lines)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_frame = function()
    for n in range(1, 10)
        gfx.frame(1, pixels)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_span_texts = function()
    for n in range(1, 10)
        gfx.spans(1, 2, span_texts)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_line_texts = function()
    for n in range(1, 10)
        gfx.lines(1, line_texts)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_frame_text = function()
    for n in range(1, 10)
        gfx.frame(1, pixel_text)
        gfx.present(1)
        wait(0.05)
    end for
end function

draw_spans
draw_span_texts
draw_blits
draw_lines
draw_line_texts
draw_frame
draw_frame_text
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
            "draw_span_texts",
            "draw_blits",
            "draw_lines",
            "draw_line_texts",
            "draw_frame",
            "draw_frame_text",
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
