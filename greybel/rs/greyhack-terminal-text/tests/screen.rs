use greybel_terminal_extension::{Command, CommandLine, SceneKind, SceneRectangle};

use crate::support::Harness;
use crate::support::terminal::{ScreenOutput, ScreenUpdate};

#[test]
fn should_show_printed_text_without_command_lines() {
    let mut harness = Harness::new();

    let update = harness.print(&format!(
        "one\n{}\ntwo",
        CommandLine::write_commands(&[Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 1
            },
            scale: 1.0,
            background: 0xff
        }])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "one\ntwo".into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_show_a_failing_command_as_its_error_line_once() {
    let mut harness = Harness::new();

    let update = harness.print(&format!(
        "before\n{}\nafter",
        CommandLine::write_commands(&[Command::Show])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "before\nterminal extension: command 0 (show): there is no scene\nafter"
                    .into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_redraw_the_screen_when_a_command_replaces_a_line() {
    let mut harness = Harness::new();

    harness.print("one\ntwo");

    let update = harness.print(&CommandLine::write_commands(&[Command::ReplaceLine {
        index: 0,
        text: "done".to_owned(),
    }]));

    assert_eq!(
        update,
        ScreenUpdate::Redraw {
            text: "one\ndone\n".into(),
        }
    );
}

#[test]
fn should_keep_a_scene_of_earlier_output_for_later_commands() {
    let mut harness = Harness::new();

    harness.print(&CommandLine::write_commands(&[Command::Scene {
        kind: SceneKind::Flat,
        area: SceneRectangle {
            x: 0.0,
            y: 0.0,
            width: 1,
            height: 1,
        },
        scale: 1.0,
        background: 0xff,
    }]));

    let update = harness.print(&format!(
        "{}\nshown",
        CommandLine::write_commands(&[Command::Show])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "shown".into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_pass_clear_on_and_empty_the_screen() {
    let mut harness = Harness::new();

    harness.print("one");

    let update = harness.show(vec![ScreenOutput::Clear]);

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Clear],
        }
    );
}
