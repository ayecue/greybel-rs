use std::fmt::Write as _;

use crate::support::deploy_fixture::{CODEC, CODEC_URI, DeployFixture};
use crate::support::editor::Exit;
use crate::support::{Harness, MAIN};

/// Everything the program printed, one print per line.
fn run(program: &str) -> String {
    let mut harness = Harness::new(&[(MAIN, program), (CODEC_URI, CODEC)]);
    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));

    harness.terminal.print_log.borrow().join("\n")
}

const LINE: &str = "create_line = function(values)
\tnumbers = []
\tstrings = []
\tfor value in values
\t\tnumbers.push(value[0])
\t\tstrings.push(value[1])
\tend for
\treturn char(27) + \"]gb;\" + [codec.MINOR, 0, values.len].join(\",\") + \"|\" + numbers.join(\",\") + \"|\" + strings.join(\"\") + char(7)
end function
";

#[test]
fn should_decode_the_fixture_commands_in_greyscript() {
    let fixture = DeployFixture::read();
    let cases = fixture.cases("batches");
    let mut program = format!("#import codec from \"codec.src\"\n{}", DeployFixture::DUMP);

    for case in cases {
        let line = case["line"].as_str().expect("a line");
        let body = &line["\u{1b}]gb;".len()..line.len() - 1];

        let _ = writeln!(
            program,
            "print(dump(codec.decode_command({})))",
            DeployFixture::to_greyscript(body)
        );
    }

    let expected: Vec<String> = cases
        .iter()
        .map(|case| DeployFixture::dump(&case["commands"]))
        .collect();

    assert_eq!(run(&program), expected.join("\n"));
}

#[test]
fn should_encode_the_fixture_responses_and_progress_in_greyscript() {
    let fixture = DeployFixture::read();
    let mut program = format!("#import codec from \"codec.src\"\n{LINE}");
    let mut expected = Vec::new();

    for case in fixture.cases("responses") {
        let calls: Vec<String> = case["greyscript"]
            .as_array()
            .expect("calls")
            .iter()
            .map(|call| format!("codec.{}", call.as_str().expect("a call")))
            .collect();

        let _ = writeln!(program, "print(create_line([{}]))", calls.join(", "));

        expected.push(case["line"].as_str().expect("a line").to_owned());
    }

    for case in fixture.cases("progress") {
        let _ = writeln!(
            program,
            "print(create_line([codec.{}]))",
            case["greyscript"].as_str().expect("a call")
        );

        expected.push(case["line"].as_str().expect("a line").to_owned());
    }

    assert_eq!(run(&program), expected.join("\n"));
}
