use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::PollKey;
use greybel_terminal_extension::{
    Area, BatchLine, Column, Command, CommandLine, DockSide, Failure, FailureEntry, FailureHistory,
    KeyHistory, KeyPress, Line, Response, Span, TransactionHistory, TransactionResult,
    TransactionStatus,
};

use crate::support::editor::{Exit as EditorExit, Feature, Launch, ResizeTerminal, TerminalArea};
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

    for (line, batch) in lines.iter().zip(&batches) {
        assert_eq!(*line, CommandLine::write_commands(batch), "{batch:?}");
    }
}

#[test]
fn should_decode_responses_in_greyscript() {
    let code = format!(
        "#import codec from \"greybel:termbase/terminal-extension\"\nfor text in [\"{}\", \"{}\", \"{}\", \"x\"]\n\tresponses = codec.decode_response(text[5:-1])\n\tresponse = null\n\tif responses != null and responses.len == 1 then response = responses[0]\n\tif response == null then print(\"null\")\n\tif response != null and response.kind == \"error\" then print(\"error \" + response.message)\n\tif response != null and response.kind == \"size\" then print(\"size \" + response.request + \" \" + response.width + \"x\" + response.height)\n\tif response != null and response.kind == \"transaction\" then print(\"transaction \" + response.result.transaction + \" \" + response.result.status + \" \" + response.result.received + \" \" + response.result.failures.len)\nend for",
        escape(&CommandLine::write_response(&Response::Error {
            message: "no request".to_owned(),
        })),
        escape(&CommandLine::write_response(&Response::Size {
            request: 20000,
            width: 1793,
            height: 993,
        })),
        escape(&CommandLine::write_response(&Response::Transaction {
            result: TransactionResult {
                transaction: 7,
                status: TransactionStatus::Incomplete,
                received: 40,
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
            Command::Blit {
                canvas: 70000,
                image: 3,
                target: area(-20000, -1, 640, 400),
                source: area(-8, -16, 64, 64),
                shade: 0,
            },
            Command::ColumnBatch {
                canvas: 1,
                image: 5,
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
                canvas: 1,
                image: 5,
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
                canvas: 1,
                lines: vec![Line {
                    x0: -2_000_000_000,
                    y0: 3,
                    x1: 2_000_000_000,
                    y1: -4,
                    color: 2,
                }],
            },
            Command::Show { canvas: 1 },
            Command::Destroy { canvas: 70000 },
        ],
        vec![
            Command::Palette { colors: Vec::new() },
            Command::ColumnBatch {
                canvas: 1,
                image: 5,
                columns: Vec::new(),
            },
            Command::SpanBatch {
                canvas: 1,
                image: 5,
                spans: Vec::new(),
            },
            Command::LineBatch {
                canvas: 1,
                lines: Vec::new(),
            },
            Command::Begin { transaction: 7 },
            Command::Commit {
                transaction: 4_000_000_000,
                command_count: 412,
            },
            Command::LightTable {
                table: 3,
                levels: 2,
                entries: vec![0, 1, 1, 0],
            },
            Command::Shading {
                canvas: 1,
                table: 3,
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
        Command::LightTable {
            table,
            levels,
            entries,
        } => format!(
            "codec.encode_light_table({table}, {levels}, {})",
            numbers(entries)
        ),
        Command::Shading { canvas, table } => format!("codec.encode_shading({canvas}, {table})"),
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
        Command::Show { canvas } => format!("codec.encode_show({canvas})"),
        Command::Destroy { canvas } => format!("codec.encode_destroy({canvas})"),
        Command::Begin { transaction } => format!("codec.encode_begin({transaction})"),
        Command::Commit {
            transaction,
            command_count,
        } => format!("codec.encode_commit({transaction}, {command_count})"),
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
    let snapshot = CommandLine::write_response(&Response::Snapshot {
        version: 1,
        time: 1100,
        width: 1200,
        height: 800,
        text_width: 1200,
        text_height: 400,
        dock: DockSide::Bottom,
        key_down: vec![5],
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
                received: 412,
                failures: vec![Failure { kind: 18 }],
            }],
            is_truncated: true,
        },
        truncation_count: 1,
        memory: 1_048_576,
    });
    let body = &snapshot[BatchLine::PREFIX.len()..snapshot.len() - 1];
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
        "#import codec from \"greybel:termbase/terminal-extension\"\nfor body in [{}]\n\tresponses = codec.decode_response(body)\n\tr = null\n\tif responses != null and responses.len == 1 then r = responses[0]\n\tif r == null then\n\t\tprint(\"null\")\n\telse if r.kind == \"size\" then\n\t\tprint(\"size \" + r.request + \" \" + r.width)\n\telse\n\t\tprint(r.time + \" \" + r.dock + \" \" + str(r.key_down) + \" \" + r.key_history.presses.len + \" \" + r.key_history.presses[3].key + \" \" + r.key_history.presses[0].id + \" \" + r.failures.failures[1].kind + \" \" + r.failures.failures[1].id + \" \" + r.transactions.results[0].transaction + \" \" + r.transactions.results[0].status + \" \" + r.transactions.results[0].failures[0].kind + \" \" + r.transactions.is_truncated + \" \" + r.truncation_count + \" \" + r.memory)\n\tend if\nend for",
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
    let line = CommandLine::new()
        .with_compression(greybel_terminal_extension::Compression::Deflate { level: 9 })
        .write(&[Command::Image {
            image: 5,
            width: 2,
            height: 1,
            pixels: vec![0, 1],
        }]);
    let code = format!(
        "#import greybel from \"greybel:util\"
#import gfx from \"greybel:canvas\"
#import term from \"greybel:terminal\"
greybel.init
computer = get_shell.host_computer
print(\"touch \" + computer.touch(home_dir, \"art.pak\"))
path = home_dir + \"/art.pak\"
computer.File(path).set_content(\"{}\")
result = greybel.upload({{\"FILES\": [path, path + \".2\"]}})
print(\"missing \" + result.is_applied + \" \" + result.reason)
progress = function(event)
\tprint(\"upload \" + event.name + \" \" + event.part + \"/\" + event.part_count + \" \" + (event.sent == event.total))
end function
report = function(event)
\tprint(\"transaction \" + event.is_applied + \" \" + event.arrived + \"/\" + event.expected)
end function
greybel.on(\"upload\", @progress)
greybel.on(\"transaction\", @report)
gfx.palette([\"ff0000\", \"00ff00\"])
result = greybel.upload({{\"FILES\": [path]}})
print(\"upload \" + result.is_applied + \" \" + result.reason)
greybel.off(\"upload\", @progress)
greybel.off(\"transaction\", @report)
art = gfx.Image.reserve(5, 2, 1)
missing = gfx.Image.reserve(9, 2, 1)
draw = function(transaction)
\ttransaction.begin
\tview = gfx.Canvas.create(0, 0, 2, 1)
\tview.blit(art, 0, 0)
\tview.blit(missing, 0, 0)
\tterm.title(\"drawn\")
\tview.show
\treturn transaction.commit
end function
transaction = greybel.Transaction.create
result = draw(transaction)
print(\"draw \" + result.is_applied + \" \" + result.arrived + \"/\" + result.expected + \" \" + result.failures[0].kind)
result = draw(transaction)
print(\"again \" + result.is_applied + \" \" + result.arrived)",
        escape(&line)
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line) && !line.is_empty())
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
            "draw 1 4/4 blit",
            "again 1 4",
        ],
        "{output}"
    );
}

#[test]
fn should_show_upload_progress_before_the_commit_and_images_after_it() {
    let lines: Vec<String> = (0..3)
        .map(|image| {
            CommandLine::new()
                .with_compression(greybel_terminal_extension::Compression::Deflate { level: 6 })
                .write(&[Command::Image {
                    image,
                    width: 2,
                    height: 1,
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
\tterm.replace_line(0, \"Loading \" + event.name + \": \" + floor(event.sent * 100 / event.total) + \"%\")
end function
print(\"Loading\")
greybel.on(\"upload\", @show_progress)
transaction = greybel.Transaction.create
transaction.begin
print(\"joined \" + (greybel.upload({{\"FILES\": [path]}}) == null))
result = transaction.commit
greybel.off(\"upload\", @show_progress)
print(\"applied \" + result.is_applied + \" \" + result.arrived)",
        escape(&lines.join("\n"))
    );
    let mut harness = Harness::new(&[(MAIN, code.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let batches: Vec<Vec<Command>> = output
        .lines()
        .filter_map(CommandLine::read_commands)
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
fn should_give_a_new_canvas_the_id_of_a_destroyed_one_and_stop_at_a_destroyed_canvas() {
    let output = output_with_features(
        "#import gfx from \"greybel:canvas\"\nfirst = gfx.Canvas.create(0, 0, 8, 8)\nsecond = gfx.Canvas.create(0, 8, 8, 8, 2)\nfirst.destroy\nthird = gfx.Canvas.create(0, 0, 4, 4)\nprint(\"ids \" + first.id + \" \" + second.id + \" \" + third.id + \" \" + second.scale)\nfirst.fill(0, 0, 1, 1, 0)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line))
        .collect();

    assert_eq!(
        lines,
        ["ids 1 2 1 2", "Runtime error: canvas 1 was destroyed"],
        "{output}"
    );
}

#[test]
fn should_skip_reserved_image_ids_and_stop_at_a_second_reserve_of_an_id() {
    let output = output_with_features(
        "#import gfx from \"greybel:canvas\"\nfirst = gfx.Image.create(1, 1, [0])\nwall = gfx.Image.reserve(2, 64, 64)\nsecond = gfx.Image.create(2, 1, [0, 0])\nprint(\"ids \" + first.id + \" \" + wall.id + \" \" + second.id)\nfloor = gfx.Image.reserve(3, 64, 128)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line))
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
fn should_answer_a_commit_at_once_after_a_poll() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\n#import gfx from \"greybel:canvas\"\ngreybel.init\ntransaction = greybel.Transaction.create\nfor is_polled in [0, 1]\n\tif is_polled then poll_input\n\ttransaction.begin\n\tgfx.palette([\"ff0000\"])\n\tstart = time\n\tresult = transaction.commit\n\tprint(\"applied \" + result.is_applied + \" fast \" + (time - start < 0.01))\nend for",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line))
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
            pressed_keys: None,
        });
    });

    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(EditorExit::Completion), "{output}");
    assert!(output.contains("result 1 a [] 400"), "{output}");
}

#[test]
fn should_skip_reserved_light_table_ids_and_stop_at_a_second_reserve_of_an_id() {
    let output = output_with_features(
        "#import gfx from \"greybel:canvas\"\ngfx.palette([\"000000\", \"ffffff\"])\nfirst = gfx.LightTable.create(1, [0, 1])\nsky = gfx.LightTable.reserve(2, 34)\nsecond = gfx.LightTable.create(2, [0, 0, 0, 1])\nprint(\"ids \" + first.id + \" \" + sky.id + \" \" + second.id + \" \" + second.levels)\nfloor = gfx.LightTable.reserve(3, 16)\nprint(\"after\")",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line))
        .collect();

    assert_eq!(
        lines,
        [
            "ids 1 2 3 2",
            "Runtime error: light table 3 (16 levels) can't be reserved: light table 3 (2 levels) has the id"
        ],
        "{output}"
    );
}

#[test]
fn should_shade_through_a_light_table_and_fail_with_one_of_the_wrong_length_in_the_simulator() {
    let output = output_with_features(
        "#import greybel from \"greybel:util\"\n#import gfx from \"greybel:canvas\"\n#import term from \"greybel:terminal\"\ngreybel.init\ngfx.palette([\"000000\", \"802020\", \"ff4040\"])\nlight = gfx.LightTable.create(2, [0, 0, 0, 0, 1, 2])\nshort = gfx.LightTable.create(2, [0, 0, 0])\nwall = gfx.Image.create(1, 2, [2, 1])\nview = gfx.Canvas.create(0, 0, 4, 4)\nview.shading(light)\nview.columns(wall, [[0, 0, 4, 0, 0, 32768, 100]])\nview.spans(wall, [[1, 0, 4, 0, 0, 0, 0, 255]])\nview.blit(wall, 2, 2)\nview.show\nprint(\"drawn\")\nview.shading(short)\nview.blit(wall, 0, 0)\nview.shading(null)\nview.blit(wall, 0, 0, 1, 1, 0, 0, 1, 1, 128)\nview.show\nwait(0.3)\nstate = term.state\nprint(\"failures \" + state.failure_count + \" \" + state.failures[-1].kind)",
        None,
    );
    let lines: Vec<&str> = output
        .lines()
        .filter(|line| !CommandLine::is_line(line) && !line.is_empty())
        .collect();

    assert_eq!(lines, ["drawn", "failures 1 blit"], "{output}");
}

#[test]
fn should_report_down_keys_through_pressed_keys_and_is_pressed() {
    let code = "#import greybel from \"greybel:util\"
greybel.init
wait(0.3)
for n in range(1, 4)
\tprint(\"keys \" + greybel.pressed_keys.join(\"+\") + \" \" + greybel.is_pressed(\"w\"))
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

        let (presses, pressed_keys) = polls
            .get(poll_count.get().saturating_sub(1))
            .cloned()
            .unwrap_or_default();

        response.respond(KeyPollResult {
            key: presses.last().or(pressed_keys.last()).copied(),
            presses: Some(presses),
            pressed_keys: Some(pressed_keys),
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
