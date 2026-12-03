use std::rc::Rc;

use greybel_io::{Io, NullIo, PrintOptions, TerminalExtension};
use greybel_terminal_extension::{Area, Command, CommandLine, Response, TerminalSize};

use crate::support::terminal_extension::{create_io, read_snapshot};

#[test]
fn should_subtract_region_from_text_size() {
    let io = TerminalExtension::attach(
        Io {
            stdout: Rc::new(NullIo),
            stdin: Rc::new(NullIo),
        },
        TerminalSize::new(1000, 600),
    );

    io.stdout.print(
        &CommandLine::write_commands(&[
            Command::Palette {
                colors: vec![0xffff_ffff],
            },
            Command::Canvas {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 256,
                    height: 128,
                },
                scale: 2 * Command::SCALE_UNIT,
            },
            Command::Fill {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 256,
                    height: 128,
                },
                color: 0,
            },
            Command::Present { canvas: 1 },
            Command::Size { request: 1 },
            Command::TextSize { request: 2 },
        ]),
        PrintOptions::default(),
    );

    assert_eq!(
        io.stdin.take_response(),
        Some(CommandLine::write_response(&Response::Size {
            request: 1,
            width: 1000,
            height: 600,
        }))
    );
    assert_eq!(
        io.stdin.take_response(),
        Some(CommandLine::write_response(&Response::Size {
            request: 2,
            width: 1000,
            height: 344,
        }))
    );
}

#[test]
fn should_repeat_unacknowledged_presses_in_snapshots() {
    let io = create_io();

    io.stdout.print(
        &CommandLine::write_commands(&[
            Command::KeyCapture { is_active: true },
            Command::State {
                request: 0,
                acknowledgement: 0,
            },
        ]),
        PrintOptions::default(),
    );

    let first = read_snapshot(
        &io.stdin
            .capture_keys(vec!["a".to_owned(), "b".to_owned()], Vec::new()),
    );
    let second = read_snapshot(
        &io.stdin
            .capture_keys(vec!["c".to_owned()], vec!["c".to_owned()]),
    );

    io.stdout.print(
        &CommandLine::write_commands(&[Command::State {
            request: 0,
            acknowledgement: 1,
        }]),
        PrintOptions::default(),
    );

    let third = read_snapshot(&io.stdin.capture_keys(vec!["d".to_owned()], Vec::new()));

    assert_eq!(
        first,
        (1, vec!["a".to_owned(), "b".to_owned()], 0, Vec::new())
    );
    assert_eq!(
        second,
        (1, vec!["a".to_owned(), "b".to_owned()], 0, Vec::new())
    );
    assert_eq!(
        third,
        (2, vec!["c".to_owned(), "d".to_owned()], 2, Vec::new())
    );
}

#[test]
fn should_report_failures_and_pressed_keys_in_snapshots() {
    let io = create_io();

    io.stdout.print(
        &CommandLine::write_commands(&[
            Command::KeyCapture { is_active: true },
            Command::Present { canvas: 9 },
            Command::State {
                request: 1,
                acknowledgement: 0,
            },
        ]),
        PrintOptions::default(),
    );

    let line = io.stdin.capture_keys(Vec::new(), vec!["W".to_owned()]);
    let Some(Ok(Response::Snapshot {
        request,
        pressed_keys,
        failures,
        failure_offset,
        ..
    })) = CommandLine::read_response(&line)
    else {
        panic!("no snapshot: {line:?}");
    };

    assert_eq!(request, 1);
    assert_eq!(pressed_keys, vec!["W".to_owned()]);
    assert_eq!(failure_offset, 0);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].kind, "present");
}
