use std::fmt::Write as _;
use std::time::Duration;

use greybel_terminal_extension::{Area, Column, Command, CommandLine, DockSide, Line, Span};

use crate::support::editor::{Exit as EditorExit, Feature, Launch, ResizeTerminal, TerminalArea};
use crate::support::{Harness, MAIN, create_mock_launch};

#[test]
fn should_encode_commands_in_greyscript_like_rust() {
    let batches = create_batches();
    let mut code = String::from(
        "#import extension from \"greybel:extension\"\n#import codec from \"greybel:termbase/terminal-extension\"\n",
    );

    for batch in &batches {
        let calls: Vec<String> = batch.iter().map(create_call).collect();

        let _ = writeln!(
            code,
            "print(\"line:\" + extension.create_line([{}]))",
            calls.join(", ")
        );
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

    for (line, batch) in lines.iter().zip(&batches) {
        assert_eq!(*line, CommandLine::write_commands(batch), "{batch:?}");
    }
}

#[test]
fn should_decode_responses_in_greyscript() {
    let code = format!(
        "#import codec from \"greybel:termbase/terminal-extension\"\nfor text in [\"{}\", \"{}\", \"x\"]\n\tresponse = codec.decode_response(text[6:-1])\n\tif response == null then print(\"null\")\n\tif response != null and response.kind == \"version\" then print(\"version \" + response.request + \" \" + response.version)\n\tif response != null and response.kind == \"size\" then print(\"size \" + response.request + \" \" + response.width + \"x\" + response.height)\nend for",
        escape(&CommandLine::write_response(
            &greybel_terminal_extension::Response::Version {
                request: 3,
                version: 1
            }
        )),
        escape(&CommandLine::write_response(
            &greybel_terminal_extension::Response::Size {
                request: 20000,
                width: 1793,
                height: 993
            }
        )),
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert!(output.contains("version 3 1\n"), "{output:?}");
    assert!(output.contains("size 20000 1793x993\n"), "{output:?}");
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
            Command::Canvas {
                canvas: 1,
                area: area(0, 10, 256, 128),
                scale: 640,
            },
            Command::Frame {
                canvas: 1,
                pixels: vec![0, 1, 2, 20000],
            },
            Command::Patch {
                canvas: 1,
                area: area(-8193, 8192, 2, 1),
                pixels: vec![0, 1],
            },
            Command::Fill {
                canvas: 1,
                area: area(0, 0, 4, 4),
                color: 2,
            },
            Command::Image {
                image: 5,
                width: 2,
                height: 1,
                pixels: vec![],
            },
            Command::Blit {
                canvas: 1,
                image: 5,
                target: area(-4, 8, 32, 32),
                source: area(0, 0, 16, 16),
                shade: 200,
            },
            Command::ColumnBatch {
                canvas: 1,
                image: 5,
                columns: vec![Column {
                    x: 0,
                    top: -10,
                    height: 120,
                    source_x: 3,
                    shade: 255,
                }],
            },
            Command::SpanBatch {
                canvas: 1,
                image: 5,
                spans: vec![Span {
                    y: 2,
                    x1: -4,
                    x2: 32,
                    u: 32768,
                    v: -81920,
                    du: 49152,
                    dv: 8192,
                    shade: 200,
                }],
            },
            Command::LineBatch {
                canvas: 1,
                lines: vec![Line {
                    x0: -2_000_000_000,
                    y0: 3,
                    x1: 2_000_000_000,
                    y1: -4,
                    color: 2,
                }],
            },
            Command::Present { canvas: 1 },
            Command::Destroy { canvas: 70000 },
            Command::KeyCapture { is_active: true },
            Command::State {
                request: 70000,
                acknowledgement: 3,
            },
        ],
    ]
}

#[expect(clippy::too_many_lines, reason = "one call per command kind")]
fn create_call(command: &Command) -> String {
    let area = |area: &Area| format!("{}, {}, {}, {}", area.x, area.y, area.width, area.height);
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
            "codec.encode_dock(\"{}\")",
            if *side == DockSide::Top {
                "top"
            } else {
                "bottom"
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
        Command::Canvas {
            canvas,
            area: canvas_area,
            scale,
        } => format!(
            "codec.encode_canvas({canvas}, {}, {scale})",
            area(canvas_area)
        ),
        Command::Frame { canvas, pixels } => {
            format!("codec.encode_frame({canvas}, {})", numbers(pixels))
        }
        Command::Patch {
            canvas,
            area: patch_area,
            pixels,
        } => format!(
            "codec.encode_patch({canvas}, {}, {})",
            area(patch_area),
            numbers(pixels)
        ),
        Command::Fill {
            canvas,
            area: fill_area,
            color,
        } => format!("codec.encode_fill({canvas}, {}, {color})", area(fill_area)),
        Command::Image {
            image,
            width,
            height,
            pixels,
        } => format!(
            "codec.encode_image({image}, {width}, {height}, {})",
            numbers(pixels)
        ),
        Command::Blit {
            canvas,
            image,
            target,
            source,
            shade,
        } => format!(
            "codec.encode_blit({canvas}, {image}, {}, {}, {shade})",
            area(target),
            area(source)
        ),
        Command::ColumnBatch {
            canvas,
            image,
            columns,
        } => {
            let columns: Vec<String> = columns
                .iter()
                .map(|column| {
                    format!(
                        "[{}, {}, {}, {}, {}]",
                        column.x, column.top, column.height, column.source_x, column.shade
                    )
                })
                .collect();

            format!(
                "codec.encode_column_batch({canvas}, {image}, [{}])",
                columns.join(", ")
            )
        }
        Command::SpanBatch {
            canvas,
            image,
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
                "codec.encode_span_batch({canvas}, {image}, [{}])",
                spans.join(", ")
            )
        }
        Command::LineBatch { canvas, lines } => {
            let lines: Vec<String> = lines
                .iter()
                .map(|line| {
                    format!(
                        "[{}, {}, {}, {}, {}]",
                        line.x0, line.y0, line.x1, line.y1, line.color
                    )
                })
                .collect();

            format!("codec.encode_line_batch({canvas}, [{}])", lines.join(", "))
        }
        Command::Present { canvas } => format!("codec.encode_present({canvas})"),
        Command::Destroy { canvas } => format!("codec.encode_destroy({canvas})"),
        Command::KeyCapture { is_active } => {
            format!("codec.encode_key_capture({})", u8::from(*is_active))
        }
        Command::State {
            request,
            acknowledgement,
        } => format!("codec.encode_state({request}, {acknowledgement})"),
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
        "#import term from \"greybel:terminal\"\nsize = term.size\nprint(\"before \" + size.width + \"x\" + size.height)\nwait(1)\nsize = term.size\nprint(\"after \" + size.width + \"x\" + size.height)",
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
            .filter(|line| !CommandLine::is_line(line))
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
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.is_available)",
        None,
    );

    assert!(output.contains("available 1"), "{output:?}");
}

#[test]
fn should_report_the_terminal_extension_unavailable_without_the_feature() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.is_available)",
        Some(Vec::new()),
    );

    assert!(output.contains("available 0"), "{output:?}");
}

#[test]
fn should_report_the_terminal_extension_available_with_the_feature() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.is_available)",
        Some(vec![Feature::TerminalExtension]),
    );

    assert!(output.contains("available 1"), "{output:?}");
}

#[test]
fn should_print_command_lines_as_text_without_the_feature() {
    let code = "#import extension from \"greybel:extension\"\n#import codec from \"greybel:termbase/terminal-extension\"\nprint(extension.create_line([codec.encode_scroll_lock(1)]))";
    let output = output_with_features(code, Some(Vec::new()));

    assert!(output.contains("]gb;"), "{output:?}");
}
