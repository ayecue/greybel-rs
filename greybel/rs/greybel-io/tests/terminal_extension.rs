use std::rc::Rc;

use greybel_io::{Io, Key, NullIo, PrintOptions, TerminalExtension};
use greybel_terminal_extension::{Area, Command, CommandLine, Response, TerminalSize};

use crate::support::extension_io::ExtensionIo;
use crate::support::snapshot_view::SnapshotView;
use crate::support::stdout_buffer::ManualClock;
use crate::support::terminal_extension::TransactionTerminal;

const HELLO: Command = Command::Hello {
    request: 1,
    version: 1,
};

#[test]
fn should_subtract_region_from_text_size() {
    let io = TerminalExtension::attach(
        Io {
            stdout: Rc::new(NullIo),
            stdin: Rc::new(NullIo),
        },
        TerminalSize::new(1000, 600),
        Rc::new(ManualClock::default()),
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
            Command::Show { canvas: 1 },
        ]),
        PrintOptions::default(),
    );

    assert_eq!(
        ExtensionIo::send_request(&io, &[Command::Size { request: 1 }])
            .map(|line| ExtensionIo::read_response(&line)),
        Some(Response::Size {
            request: 1,
            width: 1000,
            height: 600,
        })
    );
    assert_eq!(
        ExtensionIo::send_request(&io, &[Command::TextSize { request: 2 }])
            .map(|line| ExtensionIo::read_response(&line)),
        Some(Response::Size {
            request: 2,
            width: 1000,
            height: 344,
        })
    );
}

#[test]
fn should_answer_hello_with_a_snapshot_and_write_snapshots_from_then_on() {
    let terminal = TransactionTerminal::new();

    assert_eq!(ExtensionIo::read_input(&terminal.io), None);

    let hello = ExtensionIo::send_request(&terminal.io, &[HELLO]).expect("a response");

    assert!(matches!(
        ExtensionIo::read_response(&hello),
        Response::Snapshot { version: 1, .. }
    ));
    assert_eq!(terminal.poll_key(Key::Char('a')).presses, ["a"]);

    let line = ExtensionIo::read_input(&terminal.io);

    assert_eq!(
        ExtensionIo::read_input(&terminal.io),
        line,
        "an unchanged terminal writes no new snapshot"
    );
    assert_eq!(terminal.poll_key(Key::Left).presses, ["a", "LeftArrow"]);
}

#[test]
fn should_show_a_prompt_without_a_request_and_end_the_snapshots() {
    let io = ExtensionIo::create();

    ExtensionIo::send_request(&io, &[HELLO]);

    assert_eq!(io.stdin.respond_to_prompt("Name? "), None);
    assert_eq!(ExtensionIo::read_input(&io), None);
}

#[test]
fn should_answer_a_line_without_a_request_with_an_error() {
    let io = ExtensionIo::create();
    let line = ExtensionIo::send_request(&io, &[Command::Show { canvas: 1 }]).expect("a response");

    assert_eq!(
        ExtensionIo::read_response(&line),
        Response::Error {
            message: "the prompt's line has no request".to_owned()
        }
    );
}

#[test]
fn should_report_failures_in_snapshots() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.print(&CommandLine::write_commands(&[Command::Show { canvas: 9 }]));

    let line = ExtensionIo::read_input(&terminal.io).expect("a snapshot");

    assert_eq!(SnapshotView::read(&line).failures, [22]);
}

#[test]
fn should_record_keys_as_key_codes_and_skip_keys_poll_input_never_returns() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.keys.key_down.borrow_mut().push(Key::F(15));

    let first = terminal.poll_key(Key::Left);
    let second = terminal.poll_key(Key::Shift(greybel_io::Side::Left));
    let third = terminal.poll_key(Key::Char(' '));

    assert_eq!(first.presses, ["LeftArrow"]);
    assert_eq!(second, first);
    assert_eq!(third.presses, ["LeftArrow", " "]);
    assert_eq!(third.key_down, ["F15"]);
}

#[test]
fn should_report_every_key_down_in_press_order() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.keys.key_down.borrow_mut().push(Key::Char('w'));

    let first = terminal.poll_key(Key::Char('w'));

    terminal.keys.key_down.borrow_mut().push(Key::Left);

    let second = terminal.poll_key(Key::Left);

    assert_eq!(first.key_down, ["w"]);
    assert_eq!(second.key_down, ["w", "LeftArrow"]);
}
