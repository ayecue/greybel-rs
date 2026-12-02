use greybel_terminal_extension::{Command, CommandLine, Response};
use serde_json::Value;

use crate::support::CommandFixture;

#[test]
fn should_write_and_read_the_shared_command_lines() {
    let mut fixture = CommandFixture::read();
    let mut lines = Vec::new();

    for batch in fixture.batches() {
        let commands: Vec<Command> = CommandFixture::decode_json(&batch["commands"]);
        let line = CommandLine::write_commands(&commands);
        let read = CommandLine::read_commands(&line)
            .expect("a command line")
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .expect("valid commands");

        assert_eq!(read, commands, "{}", batch["name"]);
        lines.push(Value::from(line));
    }

    fixture.set_values("batches", "line", lines);

    let mut lines = Vec::new();

    for case in fixture.responses() {
        let response: Response = CommandFixture::decode_json(&case["response"]);
        let line = CommandLine::write_response(&response);

        assert_eq!(CommandLine::read_response(&line), Some(Ok(response)));
        assert_eq!(CommandLine::read_commands(&format!("{line}x")), None);
        lines.push(Value::from(line));
    }

    fixture.set_values("responses", "line", lines);
    fixture.verify();
}

#[test]
fn should_read_the_commands_before_an_invalid_encoding() {
    let mut fixture = CommandFixture::read();
    let mut messages = Vec::new();

    for case in fixture.invalid_lines() {
        let line = CommandFixture::create_invalid_line(case);
        let read = CommandLine::read_commands(&line).expect("a command line");
        let target = usize::try_from(case["commands"].as_u64().expect("a count")).expect("small");

        assert_eq!(read.len(), target + 1, "{}", case["name"]);
        assert!(
            read[..target].iter().all(Result::is_ok),
            "{}: {read:?}",
            case["name"]
        );
        assert!(read[target].is_err(), "{}: {read:?}", case["name"]);
        messages.push(Value::from(
            read[target].as_ref().expect_err("an error").to_string(),
        ));
    }

    fixture.set_values("invalid_lines", "error", messages);
    fixture.verify();
}

#[test]
fn should_ignore_non_command_lines() {
    for line in CommandFixture::read().non_command_lines() {
        assert_eq!(CommandLine::read_commands(line), None, "{line:?}");
        assert!(!CommandLine::is_line(line));
    }
}

#[test]
fn should_read_lines_after_the_probe() {
    let line = CommandLine::write_commands(&[Command::Present { canvas: 1 }]);

    assert_eq!(
        CommandLine::read_commands(&format!("{}{line}", CommandLine::PROBE)),
        Some(vec![Ok(Command::Present { canvas: 1 })])
    );
}

#[test]
fn should_use_one_character_per_small_number() {
    let line = CommandLine::write_commands(&[Command::Fill {
        canvas: 1,
        area: greybel_terminal_extension::Area {
            x: -3,
            y: 4,
            width: 100,
            height: 16383,
        },
        color: 7,
    }]);

    assert_eq!(
        line.chars().count(),
        CommandLine::PREFIX.chars().count() + 9 + 1
    );
}

#[test]
fn should_name_the_failing_command() {
    let error = greybel_terminal_extension::CommandError::MissingCanvas(3);

    assert_eq!(
        CommandLine::describe_failure(12, Some(&Command::Present { canvas: 3 }), &error),
        "terminal extension: command 12 (present): there is no canvas 3"
    );
    assert_eq!(
        CommandLine::describe_failure(0, None, &error),
        "terminal extension: command 0: there is no canvas 3"
    );
}

#[test]
fn should_record_the_newest_minor_of_the_schema() {
    let notes = include_str!("../../../../schemas/terminal-extension/.history/1.notes");
    let heading = notes
        .lines()
        .filter_map(|line| line.strip_prefix("# 1."))
        .next_back()
        .expect("a version heading");
    let minor: u16 = heading
        .split_whitespace()
        .next()
        .and_then(|minor| minor.parse().ok())
        .expect("a minor");

    assert_eq!(CommandLine::MINOR, minor);
}

#[test]
fn should_report_the_request_of_commands_with_responses() {
    assert_eq!(
        Command::Hello {
            request: 4,
            version: 1
        }
        .request(),
        Some(4)
    );
    assert_eq!(Command::Present { canvas: 1 }.request(), None);
}
