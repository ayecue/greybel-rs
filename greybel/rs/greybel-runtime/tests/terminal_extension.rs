use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::PollKey;
use greybel_terminal_extension::{
    Area, Batch, Column, Command, CommandBatch, DockSide, Failure, FailureEntry, FailureHistory,
    KeyHistory, KeyPress, Line, Placement, Point, Response, SceneImage, SceneKind, SceneModel,
    SceneRectangle, ShapeArea, Span, TransactionHistory, TransactionResult, TransactionStatus,
};

use crate::support::editor::{
    Exit as EditorExit, Feature, Launch, ResizeTerminal, TerminalArea, Terminate,
};
use crate::support::{Harness, MAIN, create_mock_launch};

#[test]
fn should_encode_commands_in_greyscript_like_rust() {
    let batches = create_batches();
    let mut code = String::from(
        "#import { create_line } from \"greybel:extension\"\n#import codec from \"greybel:termbase/terminal-extension\"\n\
         line = function(commands)\n\tnumbers = []\n\tstrings = []\n\tfor command in commands\n\t\tnumbers.push(command[0])\n\t\tstrings.push(command[1])\n\tend for\n\treturn create_line(numbers, strings)\nend function\n",
    );

    for batch in &batches {
        let calls: Vec<String> = batch.iter().map(create_call).collect();

        let _ = writeln!(code, "print(\"line:\" + line([{}]))", calls.join(", "));
    }

    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let lines: Vec<&str> = output
        .split('\n')
        .filter_map(|line| line.strip_prefix("line:"))
        .collect();

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert_eq!(lines.len(), batches.len(), "{output}");

    // GreyScript prints an `f64` as its `str` does, with at most 6 decimals, and Rust the shortest text of the double,
    // so the lines are compared by their commands; the test values have at most 6 decimals.
    for (line, batch) in lines.iter().zip(&batches) {
        let commands: Vec<Command> = CommandBatch::read_commands(line)
            .expect("a command line")
            .into_iter()
            .collect::<Result<_, _>>()
            .expect("valid commands");

        assert_eq!(&commands, batch, "{line}");
    }
}

#[test]
fn should_decode_responses_in_greyscript() {
    let code = format!(
        "#import codec from \"greybel:termbase/terminal-extension\"\nfor text in [\"{}\", \"{}\", \"{}\", \"x\"]\n\tresponses = codec.decode_response(text[5:-1])\n\tresponse = null\n\tif responses != null and responses.len == 1 then response = responses[0]\n\tif response == null then print(\"null\")\n\tif response != null and response.kind == \"error\" then print(\"error \" + response.message)\n\tif response != null and response.kind == \"size\" then print(\"size \" + response.request + \" \" + response.width + \"x\" + response.height)\n\tif response != null and response.kind == \"transaction\" then print(\"transaction \" + response.result.transaction + \" \" + response.result.status + \" \" + response.result.arrival_count + \" \" + response.result.failures.len)\nend for",
        escape(&CommandBatch::write_response(&Response::Error {
            message: "no request".to_owned(),
        })),
        escape(&CommandBatch::write_response(&Response::Size {
            request: 20000,
            width: 1793,
            height: 993,
        })),
        escape(&CommandBatch::write_response(&Response::Transaction {
            result: TransactionResult {
                transaction: 7,
                status: TransactionStatus::Incomplete,
                arrival_count: 40,
                failures: Vec::new(),
            },
        })),
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert!(output.contains("error no request\n"), "{output:?}");
    assert!(output.contains("size 20000 1793x993\n"), "{output:?}");
    assert!(output.contains("transaction 7 1 40 0\n"), "{output:?}");
    assert!(output.contains("null"), "{output:?}");
}

#[expect(clippy::too_many_lines, reason = "one literal per command kind")]
fn create_batches() -> Vec<Vec<Command>> {
    let area = |x, y, width, height| Area {
        x,
        y,
        width,
        height,
    };
    let placement = Placement {
        x: 1.0,
        y: -1.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    };

    vec![
        vec![
            Command::Hello {
                request: 1,
                version: 1,
            },
            Command::Size { request: 16384 },
            Command::TextSize { request: 3 },
            Command::Resize {
                width: 1200,
                height: 800,
            },
            Command::Maximize,
            Command::Restore,
            Command::Move { x: -10, y: 9000 },
            Command::Title {
                text: "Doom; E1M1 \u{1b}]gb;".to_owned(),
            },
            Command::Dock {
                side: DockSide::Bottom,
            },
            Command::RemoveLines { count: 3 },
            Command::ReplaceLine {
                index: 0,
                text: "<b>HP</b> 100".to_owned(),
            },
            Command::ScrollLock { is_locked: true },
            Command::ScrollLock { is_locked: false },
        ],
        vec![
            Command::Palette {
                colors: vec![0xff00_00ff, 0x00ff_0080, 0],
            },
            Command::Image {
                image: 5,
                width: 2,
                height: 1,
                has_pivot: true,
                pivot: Point { x: -0.5, y: 12.25 },
                pixels: vec![0, 1, 2, 20000],
            },
            Command::Pivot {
                image: 5,
                x: 3.0,
                y: -65536.0,
            },
            Command::Frame {
                image: 1,
                pixels: vec![0, 1, 2, 20000],
            },
            Command::Patch {
                image: 1,
                area: area(-8193, 8192, 2, 1),
                pixels: vec![0, 1],
            },
            Command::Fill {
                image: 1,
                area: area(0, 0, 4, 4),
                color: 2,
            },
            Command::Blit {
                image: 1,
                source: 5,
                area: area(-4, 8, 32, 32),
                source_area: area(0, 0, 16, 16),
                shade: 200,
            },
            Command::Blit {
                image: 70000,
                source: 3,
                area: area(-20000, -1, 640, 400),
                source_area: area(-8, -16, 64, 64),
                shade: 0,
            },
            Command::ColumnBatch {
                image: 1,
                source: 5,
                columns: vec![Column {
                    x: 0,
                    top: -10,
                    height: 120,
                    source_x: 3,
                    v: -65536,
                    dv: 98304,
                    shade: 255,
                }],
            },
            Command::SpanBatch {
                image: 1,
                source: 5,
                spans: vec![
                    Span {
                        y: 2,
                        x1: -4,
                        x2: 32,
                        u: 32768,
                        v: -81920,
                        du: 49152,
                        dv: 8192,
                        shade: 200,
                    },
                    Span {
                        y: 199,
                        x1: 0,
                        x2: 320,
                        u: i32::MAX,
                        v: i32::MIN,
                        du: -655_360,
                        dv: -2048,
                        shade: 0,
                    },
                ],
            },
            Command::LineBatch {
                image: 1,
                lines: vec![Line {
                    x0: -2_000_000_000,
                    y0: 3,
                    x1: 2_000_000_000,
                    y1: -4,
                    color: 2,
                }],
            },
            Command::DestroyImage { image: 70000 },
        ],
        vec![
            Command::Scene {
                kind: SceneKind::Flat,
                area: SceneRectangle {
                    x: 0.5,
                    y: 10.25,
                    width: 256,
                    height: 128,
                },
                scale: 2.5,
                background: 0x1020_30ff,
            },
            Command::SceneArea {
                area: SceneRectangle {
                    x: -3.0,
                    y: 0.0,
                    width: 1024,
                    height: 1,
                },
                scale: 0.5,
            },
            Command::Camera {
                x: -65536.0,
                y: 65536.0,
                zoom: 64.0,
            },
            Command::Sprite {
                object: 1,
                image: 5,
                source: area(0, 0, 2, 1),
                has_pivot: false,
                pivot: Point { x: -0.5, y: 1.5 },
                placement,
                order: -7,
            },
            Command::Rectangle {
                object: 2,
                area: ShapeArea {
                    x: -1.0,
                    y: 0.0,
                    width: 2.0,
                    height: 3.0,
                },
                fill: 0xff00_00ff,
                outline: 0xffff_ffff,
                outline_width: 0.25,
                placement: Placement {
                    x: 10.0,
                    y: -20.0,
                    rotation: -90.0,
                    scale_x: -1.0,
                    scale_y: 2.0,
                },
                order: 1,
            },
            Command::Circle {
                object: 3,
                center: Point { x: 0.0, y: 0.0 },
                radius: 8.0,
                fill: 0x00ff_00ff,
                outline: 0,
                outline_width: 0.0,
                placement,
                order: 2,
            },
            Command::Polygon {
                object: 4,
                points: vec![
                    Point { x: 0.0, y: 0.0 },
                    Point { x: 2.0, y: 0.0 },
                    Point { x: 1.0, y: 2.0 },
                ],
                fill: 0x0000_ffff,
                outline: 0xff,
                outline_width: 0.5,
                placement,
                order: 3,
            },
            Command::Segment {
                object: 5,
                x0: 0.0,
                y0: 0.0,
                x1: 10.0,
                y1: -10.0,
                color: 0xffff_ffff,
                width: 1.0,
                placement,
                order: 4,
            },
            Command::Text {
                object: 6,
                text: "HP 100 | \u{1b}]gb;".to_owned(),
                size: 8,
                color: 0xffff_ffff,
                placement,
                order: 5,
            },
            Command::Tilemap {
                object: 7,
                image: 5,
                tile_width: 8,
                tile_height: 8,
                columns: 2,
                rows: 2,
                tiles: vec![1, 0, 2, 16384],
                placement,
                order: 0,
            },
            Command::Place {
                object: 1,
                x: -2.0,
                y: 4.0,
            },
            Command::Rotate {
                object: 1,
                rotation: -11_796_480.0,
            },
            Command::Scale {
                object: 1,
                scale_x: 2.0,
                scale_y: -1.0,
            },
            Command::Order {
                object: 1,
                order: 9,
            },
            Command::Tint {
                object: 1,
                color: 0x8080_8080,
            },
            Command::Visibility {
                object: 1,
                is_visible: false,
            },
            Command::SetSprite {
                object: 1,
                image: 5,
                source: area(1, 0, 1, 1),
            },
            Command::SetText {
                object: 6,
                text: "HP 99".to_owned(),
            },
            Command::SetTiles {
                object: 7,
                area: area(0, 1, 2, 1),
                tiles: vec![4, 5],
            },
            Command::DestroyObject { object: 5 },
            Command::Show,
            Command::DestroyScene,
        ],
        vec![
            Command::Palette { colors: Vec::new() },
            Command::ColumnBatch {
                image: 1,
                source: 5,
                columns: Vec::new(),
            },
            Command::SpanBatch {
                image: 1,
                source: 5,
                spans: Vec::new(),
            },
            Command::LineBatch {
                image: 1,
                lines: Vec::new(),
            },
            Command::Polygon {
                object: 4,
                points: Vec::new(),
                fill: 0,
                outline: 0,
                outline_width: 0.0,
                placement,
                order: 0,
            },
            Command::Begin { transaction: 7 },
            Command::Commit {
                transaction: 4_000_000_000,
                command_count: 412,
            },
        ],
    ]
}

#[expect(clippy::too_many_lines, reason = "one call per command kind")]
fn create_call(command: &Command) -> String {
    let area = |area: &Area| format!("{}, {}, {}, {}", area.x, area.y, area.width, area.height);
    let rectangle =
        |area: &SceneRectangle| format!("{}, {}, {}, {}", area.x, area.y, area.width, area.height);
    let numbers = |values: &[u16]| {
        let values: Vec<String> = values.iter().map(ToString::to_string).collect();

        format!("[{}]", values.join(", "))
    };

    match command {
        Command::Hello { request, version } => {
            format!("codec.encode_hello({request}, {version})")
        }
        Command::Size { request } => format!("codec.encode_size({request})"),
        Command::TextSize { request } => format!("codec.encode_text_size({request})"),
        Command::Resize { width, height } => format!("codec.encode_resize({width}, {height})"),
        Command::Maximize => "codec.encode_maximize".to_owned(),
        Command::Restore => "codec.encode_restore".to_owned(),
        Command::Move { x, y } => format!("codec.encode_move({x}, {y})"),
        Command::Title { text } => format!("codec.encode_title(\"{}\")", escape(text)),
        Command::Dock { side } => format!(
            "codec.encode_dock(codec.DockSide.{})",
            if *side == DockSide::Top {
                "Top"
            } else {
                "Bottom"
            }
        ),
        Command::RemoveLines { count } => format!("codec.encode_remove_lines({count})"),
        Command::ReplaceLine { index, text } => {
            format!("codec.encode_replace_line({index}, \"{}\")", escape(text))
        }
        Command::ScrollLock { is_locked } => {
            format!("codec.encode_scroll_lock({})", u8::from(*is_locked))
        }
        Command::Palette { colors } => {
            let colors: Vec<String> = colors.iter().map(ToString::to_string).collect();

            format!("codec.encode_palette([{}])", colors.join(", "))
        }
        Command::Frame { image, pixels } => {
            format!("codec.encode_frame({image}, {})", numbers(pixels))
        }
        Command::Patch {
            image,
            area: patch_area,
            pixels,
        } => format!(
            "codec.encode_patch({image}, {}, {})",
            area(patch_area),
            numbers(pixels)
        ),
        Command::Fill {
            image,
            area: fill_area,
            color,
        } => format!("codec.encode_fill({image}, {}, {color})", area(fill_area)),
        Command::Image {
            image,
            width,
            height,
            has_pivot,
            pivot,
            pixels,
        } => format!(
            "codec.encode_image({image}, {width}, {height}, {}, {}, {}, {})",
            u8::from(*has_pivot),
            pivot.x,
            pivot.y,
            numbers(pixels)
        ),
        Command::Pivot { image, x, y } => format!("codec.encode_pivot({image}, {}, {})", *x, *y),
        Command::Blit {
            image,
            source,
            area: blit_area,
            source_area,
            shade,
        } => format!(
            "codec.encode_blit({image}, {source}, {}, {}, {shade})",
            area(blit_area),
            area(source_area)
        ),
        Command::ColumnBatch {
            image,
            source,
            columns,
        } => {
            let columns: Vec<String> = columns
                .iter()
                .map(|column| {
                    format!(
                        "[{}, {}, {}, {}, {}, {}, {}]",
                        column.x,
                        column.top,
                        column.height,
                        column.source_x,
                        column.v,
                        column.dv,
                        column.shade
                    )
                })
                .collect();

            format!(
                "codec.encode_column_batch({image}, {source}, [{}])",
                columns.join(", ")
            )
        }
        Command::SpanBatch {
            image,
            source,
            spans,
        } => {
            let spans: Vec<String> = spans
                .iter()
                .map(|span| {
                    format!(
                        "[{}, {}, {}, {}, {}, {}, {}, {}]",
                        span.y, span.x1, span.x2, span.u, span.v, span.du, span.dv, span.shade
                    )
                })
                .collect();

            format!(
                "codec.encode_span_batch({image}, {source}, [{}])",
                spans.join(", ")
            )
        }
        Command::LineBatch { image, lines } => {
            let lines: Vec<String> = lines
                .iter()
                .map(|line| {
                    format!(
                        "[{}, {}, {}, {}, {}]",
                        line.x0, line.y0, line.x1, line.y1, line.color
                    )
                })
                .collect();

            format!("codec.encode_line_batch({image}, [{}])", lines.join(", "))
        }
        Command::DestroyImage { image } => format!("codec.encode_destroy_image({image})"),
        Command::Scene {
            area: scene_area,
            scale,
            background,
            ..
        } => format!(
            "codec.encode_scene(codec.SceneKind.Flat, {}, {}, {background})",
            rectangle(scene_area),
            *scale
        ),
        Command::SceneArea {
            area: scene_area,
            scale,
        } => format!(
            "codec.encode_scene_area({}, {})",
            rectangle(scene_area),
            *scale
        ),
        Command::Camera { x, y, zoom } => format!("codec.encode_camera({}, {}, {})", *x, *y, *zoom),
        Command::Show => "codec.encode_show".to_owned(),
        Command::DestroyScene => "codec.encode_destroy_scene".to_owned(),
        Command::Begin { transaction } => format!("codec.encode_begin({transaction})"),
        Command::Commit {
            transaction,
            command_count,
        } => format!("codec.encode_commit({transaction}, {command_count})"),
        command => create_object_call(command),
    }
}

#[expect(clippy::too_many_lines, reason = "one call per command kind")]
fn create_object_call(command: &Command) -> String {
    let area = |area: &Area| format!("{}, {}, {}, {}", area.x, area.y, area.width, area.height);
    let numbers = |values: &[u16]| {
        let values: Vec<String> = values.iter().map(ToString::to_string).collect();

        format!("[{}]", values.join(", "))
    };
    let format_placement = |placement: &Placement| {
        format!(
            "{}, {}, {}, {}, {}",
            placement.x, placement.y, placement.rotation, placement.scale_x, placement.scale_y
        )
    };
    let shape_area =
        |area: &ShapeArea| format!("{}, {}, {}, {}", area.x, area.y, area.width, area.height);

    match command {
        Command::Sprite {
            object,
            image,
            source,
            has_pivot,
            pivot,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_sprite({object}, {image}, {}, {}, {}, {}, {}, {order})",
            area(source),
            u8::from(*has_pivot),
            pivot.x,
            pivot.y,
            format_placement(object_placement)
        ),
        Command::Rectangle {
            object,
            area: rectangle,
            fill,
            outline,
            outline_width,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_rectangle({object}, {}, {fill}, {outline}, {}, {}, {order})",
            shape_area(rectangle),
            *outline_width,
            format_placement(object_placement)
        ),
        Command::Circle {
            object,
            center,
            radius,
            fill,
            outline,
            outline_width,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_circle({object}, {}, {}, {}, {fill}, {outline}, {}, {}, {order})",
            center.x,
            center.y,
            *radius,
            *outline_width,
            format_placement(object_placement)
        ),
        Command::Polygon {
            object,
            points,
            fill,
            outline,
            outline_width,
            placement: object_placement,
            order,
        } => {
            let points: Vec<String> = points
                .iter()
                .map(|point| format!("[{}, {}]", point.x, point.y))
                .collect();

            format!(
                "codec.encode_polygon({object}, [{}], {fill}, {outline}, {}, {}, {order})",
                points.join(", "),
                *outline_width,
                format_placement(object_placement)
            )
        }
        Command::Segment {
            object,
            x0,
            y0,
            x1,
            y1,
            color,
            width,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_segment({object}, {}, {}, {}, {}, {color}, {}, {}, {order})",
            *x0,
            *y0,
            *x1,
            *y1,
            *width,
            format_placement(object_placement)
        ),
        Command::Text {
            object,
            text,
            size,
            color,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_text({object}, \"{}\", {size}, {color}, {}, {order})",
            escape(text),
            format_placement(object_placement)
        ),
        Command::Tilemap {
            object,
            image,
            tile_width,
            tile_height,
            columns,
            rows,
            tiles,
            placement: object_placement,
            order,
        } => format!(
            "codec.encode_tilemap({object}, {image}, {tile_width}, {tile_height}, {columns}, {rows}, {}, {}, {order})",
            numbers(tiles),
            format_placement(object_placement)
        ),
        Command::Place { object, x, y } => format!("codec.encode_place({object}, {}, {})", *x, *y),
        Command::Rotate { object, rotation } => {
            format!("codec.encode_rotate({object}, {})", *rotation)
        }
        Command::Scale {
            object,
            scale_x,
            scale_y,
        } => format!("codec.encode_scale({object}, {}, {})", *scale_x, *scale_y),
        Command::Order { object, order } => format!("codec.encode_order({object}, {order})"),
        Command::Tint { object, color } => format!("codec.encode_tint({object}, {color})"),
        Command::Visibility { object, is_visible } => format!(
            "codec.encode_visibility({object}, {})",
            u8::from(*is_visible)
        ),
        Command::SetSprite {
            object,
            image,
            source,
        } => format!(
            "codec.encode_set_sprite({object}, {image}, {})",
            area(source)
        ),
        Command::SetText { object, text } => {
            format!("codec.encode_set_text({object}, \"{}\")", escape(text))
        }
        Command::SetTiles {
            object,
            area: tiles_area,
            tiles,
        } => format!(
            "codec.encode_set_tiles({object}, {}, {})",
            area(tiles_area),
            numbers(tiles)
        ),
        Command::DestroyObject { object } => format!("codec.encode_destroy_object({object})"),
        command => unreachable!("{command:?} isn't an object command"),
    }
}

fn escape(text: &str) -> String {
    text.replace('"', "\"\"")
        .replace('\u{1b}', "\" + char(27) + \"")
        .replace('\u{7}', "\" + char(7) + \"")
}

#[test]
fn should_report_terminal_size_after_editor_resize() {
    let mut harness = Harness::new(&[(
        MAIN,
        "#import greybel from \"greybel:util\"\n#import term from \"greybel:terminal\"\ngreybel.init\nsize = term.size\nprint(\"before \" + size.width + \"x\" + size.height)\nwait(1)\nsize = term.size\nprint(\"after \" + size.width + \"x\" + size.height)",
    )]);
    let launch = harness.send_launch(&Launch {
        terminal_size: Some(TerminalArea {
            width: 400,
            height: 120,
        }),
        ..create_mock_launch(false, false)
    });

    let visible_lines = |harness: &Harness| -> Vec<String> {
        harness
            .terminal
            .print_log
            .borrow()
            .iter()
            .filter(|line| !CommandBatch::is_line(line))
            .cloned()
            .collect()
    };

    while visible_lines(&harness).is_empty() {
        harness.advance(Duration::from_millis(10));
        harness.run_for(10);
    }

    assert_eq!(visible_lines(&harness), ["before 400x120"]);

    harness
        .editor
        .send(&ResizeTerminal {
            size: TerminalArea {
                width: 800,
                height: 500,
            },
        })
        .expect("sent");

    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));

    assert_eq!(exit, Ok(EditorExit::Completion));
    assert_eq!(visible_lines(&harness), ["before 400x120", "after 800x500"]);
}

#[test]
fn should_start_each_program_without_the_images_of_the_previous_one() {
    let code = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
transaction = greybel.Transaction.create
transaction.begin
scene.palette(["ff0000", "00ff00"])
pixels = scene.encode([1]) * 32768
for i in range(1, 64)
	scene.Image.create(256, 128, pixels)
end for
print("upload " + transaction.commit.is_applied)
for i in range(1, 20)
	wait(0.05)
end for"#;
    let mut harness = Harness::new(&[(MAIN, code)]);
    let uploads = |harness: &Harness| -> Vec<String> {
        harness
            .terminal
            .print_log
            .borrow()
            .iter()
            .filter(|line| line.starts_with("upload "))
            .cloned()
            .collect()
    };
    let mut termination = Box::pin(harness.send_launch(&create_mock_launch(false, false)));

    while uploads(&harness).is_empty() {
        harness.advance(Duration::from_millis(10));
        harness.run_for(10);
    }

    harness.editor.send(&Terminate {}).expect("sent");

    assert_eq!(
        harness.wait(termination.as_mut()),
        Ok(EditorExit::Termination)
    );

    for _ in 0..2 {
        let launch = harness.send_launch(&create_mock_launch(false, false));

        assert_eq!(
            harness.wait_with_advance(launch, Duration::from_millis(50)),
            Ok(EditorExit::Completion)
        );
    }

    assert_eq!(uploads(&harness), ["upload 1"; 3]);
}

fn output_with_features(code: &str, features: Option<Vec<Feature>>) -> String {
    let mut harness = Harness::new(&[(MAIN, code)]);
    let mut launch = create_mock_launch(false, false);

    launch.features = features.map(|features| features.into());

    let future = harness.send_launch(&launch);
    let exit = harness.wait_with_advance(future, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");

    output
}

#[test]
fn should_report_the_terminal_extension_available_by_default() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
        None,
    );

    assert!(output.contains("available 1"), "{output:?}");
}

#[test]
fn should_report_the_terminal_extension_unavailable_without_the_feature() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
        Some(Vec::new()),
    );

    assert!(output.contains("available 0"), "{output:?}");
}

#[test]
fn should_report_the_terminal_extension_available_with_the_feature() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
        Some(vec![Feature::TerminalExtension]),
    );

    assert!(output.contains("available 1"), "{output:?}");
}

#[test]
fn should_print_command_lines_as_text_without_the_feature() {
    let code = "#import { create_line } from \"greybel:extension\"\n#import codec from \"greybel:termbase/terminal-extension\"\ncommand = codec.encode_scroll_lock(1)\nprint(create_line([command[0]], [command[1]]))";
    let output = output_with_features(code, Some(Vec::new()));

    assert!(output.contains("]gb;"), "{output:?}");
}

#[test]
fn should_decode_snapshots_with_lists_of_any_length_in_greyscript() {
    let press = |id, key, time| KeyPress { id, key, time };
    let snapshot = CommandBatch::write_response(&Response::Snapshot {
        version: 1,
        time: 1100,
        width: 1200,
        height: 800,
        text_width: 1200,
        text_height: 400,
        dock: DockSide::Bottom,
        active_keys: vec![5],
        key_history: KeyHistory {
            presses: vec![
                press(120, 97, 1000),
                press(121, 8, 1001),
                press(122, 32, 1002),
                press(123, 0, 1003),
            ],
            is_truncated: false,
        },
        failures: FailureHistory {
            failures: vec![
                FailureEntry { id: 5, kind: 18 },
                FailureEntry { id: 6, kind: 20 },
            ],
            is_truncated: false,
        },
        transactions: TransactionHistory {
            results: vec![TransactionResult {
                transaction: 9,
                status: TransactionStatus::OverLimit,
                arrival_count: 412,
                failures: vec![Failure { kind: 18 }],
            }],
            is_truncated: true,
        },
        truncation_count: 1,
        memory: 1_048_576,
    });
    let body = &snapshot[Batch::PREFIX.len()..snapshot.len() - 1];
    let bodies = [
        body.to_owned(),
        "0,0,1|0,-3,1793,993|".to_owned(),
        body.replacen("|1,", "|", 1),
        body.replacen(",4,120,", ",-1,120,", 1),
        body.replacen(",4,120,", ",5,120,", 1),
        format!("{body},1"),
        body.replacen("0,0,1|", "0,0,2|", 1),
        body.replacen('|', ";", 1),
        format!("{body}x"),
        body.replacen(",1,1048576", ",1048576", 1),
    ];
    let code = format!(
        "#import codec from \"greybel:termbase/terminal-extension\"\nfor body in [{}]\n\tresponses = codec.decode_response(body)\n\tr = null\n\tif responses != null and responses.len == 1 then r = responses[0]\n\tif r == null then\n\t\tprint(\"null\")\n\telse if r.kind == \"size\" then\n\t\tprint(\"size \" + r.request + \" \" + r.width)\n\telse\n\t\tprint(r.time + \" \" + r.dock + \" \" + str(r.active_keys) + \" \" + r.key_history.presses.len + \" \" + r.key_history.presses[3].key + \" \" + r.key_history.presses[0].id + \" \" + r.failures.failures[1].kind + \" \" + r.failures.failures[1].id + \" \" + r.transactions.results[0].transaction + \" \" + r.transactions.results[0].status + \" \" + r.transactions.results[0].failures[0].kind + \" \" + r.transactions.is_truncated + \" \" + r.truncation_count + \" \" + r.memory)\n\tend if\nend for",
        bodies
            .iter()
            .map(|body| format!("\"{}\"", escape(body)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [
            "1100 1 [5] 4 0 120 20 6 9 2 18 1 1 1048576",
            "size -3 1793",
            "null",
            "null",
            "null",
            "null",
            "null",
            "null",
            "null",
            "null",
        ],
        "{body}"
    );
}

#[test]
fn should_upload_a_pack_and_apply_transactions_in_the_simulator() {
    let line = CommandBatch::new()
        .with_compression(greybel_terminal_extension::Compression::Deflate { level: 9 })
        .write(&[Command::Image {
            image: 5,
            width: 2,
            height: 1,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            pixels: vec![0, 1],
        }]);
    let code = format!(
        "#import greybel from \"greybel:util\"
#import scene from \"greybel:scene\"
#import term from \"greybel:terminal\"
greybel.init
computer = get_shell.host_computer
print(\"touch \" + computer.touch(home_dir, \"art.pak\"))
path = home_dir + \"/art.pak\"
computer.File(path).set_content(\"{}\")
result = greybel.upload({{\"FILES\": [path, path + \".2\"]}})
print(\"missing \" + result.is_applied + \" \" + result.reason)
progress = function(event)
\tprint(\"upload \" + event.name + \" \" + event.part + \"/\" + event.part_count + \" \" + (event.progress == event.total))
end function
report = function(event)
\tprint(\"transaction \" + event.is_applied + \" \" + event.arrival_count + \"/\" + event.command_count)
end function
greybel.on(\"upload\", @progress)
greybel.on(\"transaction\", @report)
scene.palette([\"ff0000\", \"00ff00\"])
result = greybel.upload({{\"FILES\": [path]}})
print(\"upload \" + result.is_applied + \" \" + result.reason)
greybel.off(\"upload\", @progress)
greybel.off(\"transaction\", @report)
art = scene.Image.reserve(5, 2, 1)
missing = scene.Image.reserve(9, 2, 1)
screen = scene.Image.create(2, 1, [0, 0])
view = scene.Scene.create(0, 0, 2, 1)
view.add_sprite(screen, 0, 0)
draw = function(transaction)
\ttransaction.begin
\tscreen.blit(art, 0, 0)
\tscreen.blit(missing, 0, 0)
\tterm.title(\"drawn\")
\tview.show
\treturn transaction.commit
end function
transaction = greybel.Transaction.create
result = draw(transaction)
print(\"draw \" + result.is_applied + \" \" + result.arrival_count + \"/\" + result.command_count + \" \" + result.failures[0].kind)
result = draw(transaction)
print(\"again \" + result.is_applied + \" \" + result.arrival_count)",
        escape(&line)
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line) && !line.is_empty())
        .collect();

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert_eq!(
        lines,
        [
            "touch 1",
            "missing 0 the upload file /home/test/art.pak.2 is missing",
            "upload art.pak 1/1 1",
            "transaction 1 1/1",
            "upload 1 ",
            "draw 1 3/3 blit",
            "again 1 3",
        ],
        "{output}"
    );
}

#[test]
fn should_show_upload_progress_before_the_commit_and_images_after_it() {
    let lines: Vec<String> = (0..3)
        .map(|image| {
            CommandBatch::new()
                .with_compression(greybel_terminal_extension::Compression::Deflate { level: 6 })
                .write(&[Command::Image {
                    image,
                    width: 2,
                    height: 1,
                    has_pivot: false,
                    pivot: Point { x: 0.0, y: 0.0 },
                    pixels: vec![0, 1],
                }])
        })
        .collect();
    let code = format!(
        "#import greybel from \"greybel:util\"
#import term from \"greybel:terminal\"
greybel.init
computer = get_shell.host_computer
computer.touch(home_dir, \"art.pak\")
path = home_dir + \"/art.pak\"
computer.File(path).set_content(\"{}\")
show_progress = function(event)
\tterm.replace_line(0, \"Loading \" + event.name + \": \" + floor(event.progress * 100 / event.total) + \"%\")
end function
print(\"Loading\")
greybel.on(\"upload\", @show_progress)
transaction = greybel.Transaction.create
transaction.begin
print(\"joined \" + (greybel.upload({{\"FILES\": [path]}}) == null))
result = transaction.commit
greybel.off(\"upload\", @show_progress)
print(\"applied \" + result.is_applied + \" \" + result.arrival_count)",
        escape(&lines.join("\n"))
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let batches: Vec<Vec<Command>> = output
        .lines()
        .filter_map(CommandBatch::read_commands)
        .map(|commands| {
            commands
                .into_iter()
                .map(|command| command.expect("a command"))
                .collect()
        })
        .collect();
    let find_batch = |is_match: &dyn Fn(&Command) -> bool| {
        batches
            .iter()
            .position(|batch| batch.iter().any(is_match))
            .unwrap_or_else(|| panic!("no such command: {output}"))
    };
    let progress: Vec<usize> = batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            batch
                .iter()
                .any(|command| matches!(command, Command::ReplaceLine { .. }))
        })
        .map(|(index, _)| index)
        .collect();
    let first_image = find_batch(&|command| matches!(command, Command::Image { .. }));
    let commit = find_batch(&|command| matches!(command, Command::Commit { .. }));

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert!(output.contains("joined 1"), "{output}");
    assert!(output.contains("applied 1 3"), "{output}");
    assert_eq!(progress.len(), 3, "{output}");
    assert!(
        progress.iter().all(|&index| index < first_image),
        "{output}"
    );
    assert_eq!(first_image, commit, "{output}");
    assert_eq!(
        batches[commit]
            .iter()
            .filter(|command| matches!(command, Command::Image { .. }))
            .count(),
        3
    );
}

#[test]
fn should_give_a_new_object_the_id_of_a_destroyed_one_and_stop_at_a_destroyed_object() {
    let output = output_with_features(
        "#import scene from \"greybel:scene\"\nview = scene.Scene.create(0, 0, 8, 8)\nfirst = view.add_rectangle(0, 0, 1, 1, \"ff0000\")\nsecond = view.add_circle(4, 4, 2, \"00ff00\")\nfirst.destroy\nthird = view.add_text(\"a\", 0, 0, 8)\nprint(\"ids \" + first.id + \" \" + second.id + \" \" + third.id)\nfirst.move(1, 1)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();

    assert_eq!(
        lines,
        ["ids 1 2 1", "Runtime error: scene object 1 was destroyed"],
        "{output}"
    );
}

#[test]
fn should_stop_at_a_second_scene_until_the_first_is_destroyed() {
    let output = output_with_features(
        "#import scene from \"greybel:scene\"\nfirst = scene.Scene.create(0, 0, 8, 8)\nbox = first.add_rectangle(0, 0, 1, 1, \"ff0000\")\nfirst.destroy\nsecond = scene.Scene.create(0, 0, 4, 4)\nprint(\"second \" + second.width)\nbox.move(1, 1)\nprint(\"after\")",
        None,
    );
    let twice = output_with_features(
        "#import scene from \"greybel:scene\"\nfirst = scene.Scene.create(0, 0, 8, 8)\nsecond = scene.Scene.create(0, 0, 4, 4)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();

    assert_eq!(
        lines,
        ["second 4", "Runtime error: scene object 1 was destroyed"],
        "{output}"
    );
    assert_eq!(
        twice.trim(),
        "Runtime error: the terminal has a scene; destroy it before creating another"
    );
}

#[test]
fn should_skip_reserved_image_ids_and_stop_at_a_second_reserve_of_an_id() {
    let output = output_with_features(
        "#import scene from \"greybel:scene\"\nfirst = scene.Image.create(1, 1, [0])\nwall = scene.Image.reserve(2, 64, 64)\nsecond = scene.Image.create(2, 1, [0, 0])\nprint(\"ids \" + first.id + \" \" + wall.id + \" \" + second.id)\nfloor = scene.Image.reserve(3, 64, 128)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();

    assert_eq!(
        lines,
        [
            "ids 1 2 3",
            "Runtime error: image 3 (64 × 128) can't be reserved: image 3 (2 × 1) has the id"
        ],
        "{output}"
    );
}

#[test]
fn should_stop_at_a_commit_without_begin_and_at_a_second_open_transaction() {
    let commit = output_with_features(
        "#import greybel from \"greybel:util\"\ngreybel.init\ntransaction = greybel.Transaction.create\ntransaction.commit\nprint(\"after\")",
        None,
    );
    let begin = output_with_features(
        "#import greybel from \"greybel:util\"\ngreybel.init\nfirst = greybel.Transaction.create\nsecond = greybel.Transaction.create\nfirst.begin\nsecond.begin\nprint(\"after\")",
        None,
    );

    assert_eq!(
        commit.trim(),
        "Runtime error: Transaction.commit without begin"
    );
    assert!(
        begin.ends_with("Runtime error: a transaction is open; commit it before the next begin"),
        "{begin:?}"
    );
    assert!(!begin.contains("after"), "{begin:?}");
}

#[test]
fn should_respond_to_a_commit_at_once_after_a_poll() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\ngreybel.init\ntransaction = greybel.Transaction.create\nfor is_polled in [0, 1]\n\tif is_polled then poll_input\n\ttransaction.begin\n\tscene.palette([\"ff0000\"])\n\tstart = time\n\tresult = transaction.commit\n\tprint(\"applied \" + result.is_applied + \" fast \" + (time - start < 0.01))\nend for",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();

    assert_eq!(lines, ["applied 1 fast 1", "applied 1 fast 1"], "{output}");
}

#[test]
fn should_read_the_size_after_a_window_command_and_keys_from_snapshots() {
    let code = "#import greybel from \"greybel:util\"
#import term from \"greybel:terminal\"
available = greybel.init
term.resize(400, 300)
size = term.size
key = greybel.poll_input
wait(0.3)
next = greybel.poll_input
print(\"result \" + available + \" \" + key + \" [\" + next + \"] \" + size.width)";
    let mut harness = Harness::new(&[(MAIN, code)]);
    let poll_count = std::cell::Cell::new(0);

    harness.page().handle(move |_: PollKey, response, _next| {
        poll_count.set(poll_count.get() + 1);

        let key = (poll_count.get() == 1).then_some(Key::Char('a'));

        response.respond(KeyPollResult {
            key,
            presses: key.into_iter().collect::<Vec<_>>().into(),
            active_keys: None,
        });
    });

    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert!(output.contains("result 1 a [] 400"), "{output}");
}

#[test]
fn should_show_a_scene_and_report_a_failing_object_change_in_the_simulator() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\n#import term from \"greybel:terminal\"\ngreybel.init\nscene.palette([\"000000\", \"802020\", \"ff4040\"])\nwall = scene.Image.create(1, 2, [2, 1])\nview = scene.Scene.create(0, 0, 4, 4)\nbrick = view.add_sprite(wall, 1, 1)\nlabel = view.add_text(\"hi\", 0, 0, 4)\nbrick.rotate(90)\nview.show\nprint(\"drawn\")\nbrick.set_image(wall, 0, 1, 1, 2)\nlabel.set_text(\"ho\")\nview.show\nwait(0.3)\nstate = term.state\nprint(\"failures \" + state.failure_count + \" \" + state.failures[-1].kind + \" \" + state.memory)",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line) && !line.is_empty())
        .collect();

    assert_eq!(lines, ["drawn", "failures 1 set_sprite 74"], "{output}");
}

#[test]
fn should_report_active_keys_through_the_poll_response_and_key_state() {
    let code = "#import greybel from \"greybel:util\"
greybel.init
wait(0.3)
for n in range(1, 4)
\tprint(\"keys \" + greybel.active_keys.join(\"+\") + \" \" + greybel.is_key_active(\"w\"))
\twait(0.3)
end for";
    let mut harness = Harness::new(&[(MAIN, code)]);
    let poll_count = std::cell::Cell::new(0_usize);
    let w = Key::Char('w');
    let polls = [
        (vec![w], vec![w]),
        (vec![Key::Left], vec![w, Key::Left]),
        (Vec::new(), vec![w]),
        (Vec::new(), Vec::new()),
    ];

    harness.page().handle(move |_: PollKey, response, _next| {
        poll_count.set(poll_count.get() + 1);

        let (presses, active_keys) = polls
            .get(poll_count.get().saturating_sub(1))
            .cloned()
            .unwrap_or_default();

        response.respond(KeyPollResult {
            key: presses.last().or(active_keys.last()).copied(),
            presses: Some(presses),
            active_keys: Some(active_keys),
        });
    });

    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| line.starts_with("keys"))
        .collect();

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert_eq!(
        lines,
        ["keys w 1", "keys w+LeftArrow 1", "keys w 1", "keys  0"],
        "{output}"
    );
}

#[test]
fn should_stop_at_a_scene_size_with_fractional_scene_pixels() {
    let output = output_with_features(
        "#import scene from \"greybel:scene\"\nlevel = scene.Level.create(0.5, 1.25, 16, 8, 1.5)\nprint(\"level \" + level.x + \" \" + level.y + \" \" + level.scale)\nlevel.move(2.5, 0, 16, 8.5)\nprint(\"after\")",
        None,
    );
    let second_output = output_with_features(
        "#import scene from \"greybel:scene\"\nview = scene.Scene.create(0, 0, 320, 278.4)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();

    assert_eq!(
        lines,
        [
            "level 0.5 1.25 1.5",
            "Runtime error: scene height 8.5 isn't an integer number of scene pixels"
        ],
        "{output}"
    );
    assert_eq!(
        second_output.trim(),
        "Runtime error: scene height 278.4 isn't an integer number of scene pixels"
    );
}

#[test]
fn should_place_screen_objects_and_follow_image_pivots_in_the_simulator() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\n#import term from \"greybel:terminal\"\ngreybel.init\nscene.palette([\"000000\", \"802020\", \"ff4040\"])\nimp = scene.Image.create(2, 4, [1, 1, 2, 2, 2, 2, 1, 1], 1, 4)\nlevel = scene.Space.create(0.5, 0, 32, 16, 1.5)\nmonster = level.add_billboard(imp, 64, 0, 0)\nweapon = level.screen.add_sprite(imp, 10, 12)\nlabel = level.screen.add_text(\"A\", 0, 0, 8)\nmonster.x = 60\nweapon.x = 12\nweapon.rotation = 90\nlevel.place([monster, weapon])\nimp.set_pivot(0.5, 3)\nlevel.show\nwait(0.3)\nprint(\"failures \" + term.state.failure_count + \" \" + imp.pivot_x + \" \" + level.screen.is_destroyed)\nlevel.destroy\nprint(\"destroyed \" + level.screen.is_destroyed)\nlabel.set_text(\"B\")",
        None,
    );
    let mut model = SceneModel::default();

    for line in output.lines().filter(|line| CommandBatch::is_line(line)) {
        for command in CommandBatch::read_commands(line)
            .into_iter()
            .flatten()
            .flatten()
        {
            if matches!(command, Command::DestroyScene) {
                break;
            }

            model.apply(&command).expect("a valid command");
        }
    }

    let text: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line) && !line.is_empty())
        .collect();
    let objects: Vec<(u32, &str, f64, f64)> = model
        .objects()
        .map(|(id, object)| {
            (
                id,
                object.content.kind(),
                object.placement.x,
                object.placement.rotation,
            )
        })
        .collect();

    assert_eq!(
        text,
        [
            "failures 0 0.5 0",
            "destroyed 1",
            "Runtime error: scene object 3 was destroyed"
        ],
        "{output}"
    );
    assert_eq!(
        objects,
        [
            (1, "billboard", 60.0, 0.0),
            (2, "sprite", 12.0, 90.0),
            (3, "text", 0.0, 0.0)
        ]
    );
    assert_eq!(
        model.image(1).and_then(SceneImage::pivot),
        Some(Point { x: 0.5, y: 3.0 })
    );
    assert_eq!(model.scene().map(|scene| scene.area.x), Some(0.5));
}
