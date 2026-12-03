use greybel_io::{LineChange, Output, OutputLineTable, PrintOptions, TextScreen};
use greybel_terminal_extension::{Area, Command, CommandLine, TerminalSize};

use crate::support::text_screen::print;

#[test]
fn should_replace_a_full_line() {
    let mut screen = TextScreen::default();

    print(&mut screen, "10%", false);

    print(&mut screen, "20%", true);

    assert_eq!(screen.lines(), ["20%", ""]);
}

#[test]
fn should_replace_an_open_line_in_place() {
    let mut screen = TextScreen::default();

    screen.print(
        "loading",
        PrintOptions {
            new_line: false,
            replace: false,
        },
    );

    print(&mut screen, "done", true);

    assert_eq!(screen.lines(), ["done", ""]);
}

#[test]
fn should_only_print_when_replacing_on_a_blank_screen() {
    let mut screen = TextScreen::default();
    let options = PrintOptions {
        new_line: true,
        replace: false,
    };
    let batch = [
        Output::Print {
            text: "a".into(),
            options,
        },
        Output::Clear,
        Output::Print {
            text: "b".into(),
            options: PrintOptions {
                replace: true,
                ..options
            },
        },
    ];

    screen.apply(&batch);

    assert_eq!(screen.text(), "b\n");
}

#[test]
fn should_replace_only_the_last_of_several_lines() {
    let mut screen = TextScreen::default();

    print(&mut screen, "a\nb", false);

    print(&mut screen, "c", true);

    assert_eq!(screen.lines(), ["a", "c", ""]);
}

#[test]
fn should_remove_the_oldest_lines_over_a_limit() {
    let mut screen = TextScreen::default();

    print(&mut screen, "a\nb\nc\nd", false);

    assert_eq!(screen.remove_lines_over(2), 3);
    assert_eq!(screen.lines(), ["d", ""]);
    assert_eq!(screen.remove_lines_over(0), 1);
    assert_eq!(screen.lines(), [""]);
}

#[test]
fn should_hide_terminal_extension_command_lines() {
    let mut screen = TextScreen::default();

    screen.print("a", PrintOptions::default());
    screen.print(
        &format!(
            "<alpha=#00>{}",
            CommandLine::write_commands(&[Command::Hello {
                request: 1,
                version: 1
            }])
        ),
        PrintOptions::default(),
    );
    screen.print(
        &format!(
            "b\n{}\nc",
            CommandLine::write_commands(&[Command::ScrollLock { is_locked: false }])
        ),
        PrintOptions::default(),
    );

    assert_eq!(screen.text(), "a\nb\nc\n");
}

#[test]
fn should_execute_extension_commands_in_order_with_the_text() {
    let mut screen = TextScreen::default();

    print(&mut screen, "one\ntwo\nthree", false);
    print(
        &mut screen,
        &format!(
            "{}\nfour\n{}",
            CommandLine::write_commands(&[Command::RemoveLines { count: 2 }]),
            CommandLine::write_commands(&[Command::ReplaceLine {
                index: 1,
                text: "ONE".to_owned()
            }])
        ),
        false,
    );

    assert_eq!(screen.lines(), ["ONE", "four", ""]);
}

#[test]
fn should_change_prior_lines_from_the_same_print() {
    let mut screen = TextScreen::default();

    print(
        &mut screen,
        &format!(
            "one\ntwo\nthree\n{}\n{}\nfour",
            CommandLine::write_commands(&[Command::RemoveLines { count: 1 }]),
            CommandLine::write_commands(&[Command::ReplaceLine {
                index: 0,
                text: "TWO".to_owned()
            }])
        ),
        false,
    );

    assert_eq!(screen.lines(), ["one", "TWO", "four", ""]);
}

#[test]
fn should_print_nothing_for_a_print_of_only_commands() {
    let mut screen = TextScreen::default();

    print(&mut screen, "a", false);
    print(
        &mut screen,
        &CommandLine::write_commands(&[Command::ScrollLock { is_locked: true }]),
        false,
    );

    assert_eq!(screen.lines(), ["a", ""]);
    assert!(screen.is_scroll_lock_active());
}

#[test]
fn should_display_command_failure_as_a_line() {
    let mut screen = TextScreen::default();

    print(
        &mut screen,
        &CommandLine::write_commands(&[Command::Present { canvas: 3 }]),
        false,
    );
    print(
        &mut screen,
        "\u{1b}]gb;\u{4000}\u{4001}\u{4063}\u{7}",
        false,
    );

    assert_eq!(
        screen.lines(),
        [
            "terminal extension: command 0 (present): there is no canvas 3",
            "terminal extension: command 0: the line isn't valid termbase text: no variant 99 of `Command`",
            ""
        ]
    );
}

#[test]
fn should_retain_canvas_layer_and_size_request_after_clear() {
    let mut screen = TextScreen::default();

    print(
        &mut screen,
        &CommandLine::write_commands(&[
            Command::Palette {
                colors: vec![0xffff_ffff],
            },
            Command::Canvas {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                scale: 256,
            },
            Command::Frame {
                canvas: 1,
                pixels: vec![0],
            },
            Command::Present { canvas: 1 },
            Command::Resize {
                width: 800,
                height: 500,
            },
        ]),
        false,
    );
    screen.clear();

    assert_eq!(screen.canvas_layer().scene().placements.len(), 1);
    assert_eq!(screen.size(), Some(TerminalSize::new(800, 500)));
}

#[test]
fn should_report_line_changes_of_a_print_in_order() {
    let mut screen = TextScreen::default();

    print(&mut screen, "one\ntwo\nthree", false);

    let changes = screen.print(
        &format!(
            "{}\nfour\n{}\n\u{1b}]gb;\u{4000}\u{4001}\u{4063}\u{7}",
            CommandLine::write_commands(&[Command::RemoveLines { count: 2 }]),
            CommandLine::write_commands(&[Command::ReplaceLine {
                index: 1,
                text: "ONE".to_owned()
            }])
        ),
        PrintOptions {
            new_line: true,
            replace: false,
        },
    );

    assert_eq!(
        changes,
        [
            LineChange::RemoveLines { count: 2 },
            LineChange::Text {
                text: "four".into(),
                options: PrintOptions {
                    new_line: true,
                    replace: false,
                },
            },
            LineChange::ReplaceLine {
                index: 1,
                text: "ONE".into(),
            },
            LineChange::Text {
                text: "terminal extension: command 0: the line isn't valid termbase text: no variant 99 of `Command`".into(),
                options: PrintOptions {
                    new_line: true,
                    replace: false,
                },
            },
        ]
    );
}

#[test]
fn should_preserve_output_line_conversion_through_line_replacement_or_removal() {
    let mut screen = TextScreen::default();
    let mut plain = OutputLineTable::default();
    let mut show = |text: &str| {
        for change in screen.print(text, PrintOptions::default()) {
            plain.apply(&change, |line| line.replace('|', "\n"));
        }
    };

    show("a|b\nc\nd");
    show(&CommandLine::write_commands(&[Command::ReplaceLine {
        index: 2,
        text: "x|y".to_owned(),
    }]));
    show(&CommandLine::write_commands(&[Command::RemoveLines {
        count: 1,
    }]));

    assert_eq!(plain.lines(), ["x\ny", "c", ""]);
}

#[test]
fn should_print_command_lines_as_text_without_the_extension() {
    let mut screen = TextScreen::default();

    screen.set_extension_active(false);

    let command_line = CommandLine::write_commands(&[Command::ScrollLock { is_locked: true }]);

    print(&mut screen, &format!("a\n{command_line}\nb"), false);

    assert_eq!(screen.lines(), ["a", command_line.as_str(), "b", ""]);
    assert!(!screen.is_scroll_lock_active());
}
