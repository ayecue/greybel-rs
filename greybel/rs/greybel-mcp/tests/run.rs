use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_run_a_program_with_its_params_and_input() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "name = user_input(\"Name: \")\nprint(\"<b>hi</b> \" + name + \" \" + params[0])",
                    "params": ["p1"],
                    "input": ["Ada"],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(
            text,
            "The program completed.\n\nTerminal:\nName: Ada\nhi Ada p1\n"
        );
    });
}

#[test]
fn should_report_a_crash_and_terminate_a_program_out_of_time() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (crash, _) = client.call("run", json!({ "code": "x = {}.y" })).await;
        let (timeout, _) = client
            .call(
                "run",
                json!({ "code": "while true\nend while", "timeout_seconds": 0.5 }),
            )
            .await;
        let (input, _) = client
            .call(
                "run",
                json!({ "code": "a = user_input(\"a: \")\nb = user_input(\"b: \")\nprint(a + \"|\" + b)", "input": ["1"] }),
            )
            .await;

        assert!(crash.starts_with("The program failed: "), "{crash}");
        assert!(crash.contains("at code.src:1:"), "{crash}");
        assert!(
            timeout.starts_with("The program was terminated after 0.5 seconds."),
            "{timeout}"
        );
        assert!(input.ends_with("Terminal:\na: 1\nb: 1|\n"), "{input}");
    });
}

#[test]
fn should_note_tags_the_terminal_shows_as_text() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call("run", json!({ "code": "print(\"<colr=red>x\")" }))
            .await;

        assert!(
            text.ends_with("\n\nNotes:\nLine 1: TextMesh Pro shows `<colr=red>` as text."),
            "{text}"
        );
    });
}

#[test]
fn should_report_the_styles_of_the_terminal() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run",
                json!({ "code": "print(\"<color=#FF0000>red</color> plain\")", "report": true }),
            )
            .await;

        assert!(
            text.ends_with("\n\nStyles:\nUnlisted lines are plain #00F0DD at 16.5px.\n1: \"red\" #FF0000 | \" plain\""),
            "{text}"
        );
    });
}

#[test]
fn should_add_a_screenshot_of_the_terminal_window() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let result = client
            .call_for_result(
                "run",
                json!({ "code": "print(\"hi\")", "screenshot": true, "window_width": 400, "window_height": 120 }),
            )
            .await;

        let image = &result["content"][1];
        let png = STANDARD
            .decode(image["data"].as_str().expect("image data"))
            .expect("base64");

        assert_eq!(
            (
                image["type"].as_str(),
                image["mimeType"].as_str(),
                &png[..8],
                u32::from_be_bytes(png[16..20].try_into().expect("width")),
                u32::from_be_bytes(png[20..24].try_into().expect("height")),
            ),
            (
                Some("image"),
                Some("image/png"),
                &b"\x89PNG\r\n\x1a\n"[..],
                400,
                120
            )
        );
    });
}

#[test]
fn should_note_output_over_the_limit() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run",
                json!({ "code": "print(\"a\" * 100000)\nprint(\"b\" * 70000)" }),
            )
            .await;

        assert!(
            text.ends_with("\n\nNotes:\nGrey Hack discarded the oldest 10000 characters of output printed between two terminal updates: it sends at most 160000 at once, so print less or wait between prints."),
            "{}",
            &text[text.len().saturating_sub(300)..]
        );
    });
}

#[test]
fn should_test_a_program_over_several_cases() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"hi \" + params[0])",
                    "cases": [
                        { "name": "greets", "params": ["a"], "expected_output": "hi a\n" },
                        { "params": ["b"], "expected_output": "hi c", "contains": ["zz"] },
                        { "params": [], "expected_exit": "crash" },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(
            text,
            "2 of 3 cases passed.\n\nPASS 1 \"greets\"\nFAIL 2\n  The output differs at line 1: expected \"hi c\", got \"hi b\".\n  The terminal doesn't contain \"zz\".\n  Terminal:\n  hi b\nPASS 3"
        );
    });
}

#[test]
fn should_run_programs_in_one_world() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "programs": [
                        { "name": "writer", "code": "computer = get_shell.host_computer\ncomputer.touch(home_dir, \"note.txt\")\ncomputer.File(home_dir + \"/note.txt\").set_content(\"hello\")" },
                        { "name": "reader", "code": "print(get_shell.host_computer.File(home_dir + \"/note.txt\").get_content)", "start_delay_seconds": 1 },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(
            text,
            "Program 1 \"writer\": The program completed.\nTerminal:\n\n\nProgram 2 \"reader\": The program completed.\nTerminal:\nhello\n"
        );
    });
}

#[test]
fn should_refuse_fields_of_one_program_with_programs() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let programs = json!([{ "code": "print(1)" }, { "code": "print(2)" }]);
        let mut replies = Vec::new();

        for extra in [
            json!({ "code": "print(3)" }),
            json!({ "input": ["a"] }),
            json!({ "breakpoints": [{ "line": 1 }] }),
            json!({}),
        ] {
            let mut request = json!({ "programs": programs });

            request
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            replies.push(client.call("run", request).await);
        }

        let one_program_result = client
            .call("run", json!({ "programs": [{ "code": "print(1)" }] }))
            .await;

        assert_eq!(
            replies[0],
            (
                "Give either one program (`code`, `path` or `project`) or `programs`.".to_owned(),
                true
            )
        );
        assert_eq!(
            replies[1],
            (
                "`input` belongs to each of `programs`; give it there.".to_owned(),
                true
            )
        );
        assert_eq!(
            replies[2],
            (
                "`breakpoints` takes one program, not `programs`.".to_owned(),
                true
            )
        );
        assert!(!replies[3].1, "{}", replies[3].0);
        assert_eq!(
            one_program_result,
            ("Provide from 2 to 8 `programs`.".to_owned(), true)
        );
    });
}

#[test]
fn should_match_grey_hack_poll_input_key_semantics() {
    // Each poll is 0.2 s away from a key change, since Windows' timers overshoot each wait by up to 16 ms.
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "polls = []\nfor i in range(1, 7)\n  polls.push(poll_input)\n  wait(0.6)\nend for\nprint(\"polled \" + polls.join(\",\"))\nprint(\"pressed \" + user_input(\"\", false, true))",
                    "keys": [
                        { "key": "d", "duration_seconds": 1.4 },
                        { "key": "x", "at_seconds": 0.2 },
                        { "key": "y", "at_seconds": 0.4 },
                        { "key": "s", "at_seconds": 2.0, "duration_seconds": 1.4 },
                        { "key": "UpArrow", "at_seconds": 5.0 },
                    ],
                }),
            )
            .await;
        let (unknown_key_error, is_unknown_key_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "keys": [{ "key": "Hyper" }] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("polled d,y,,,s,s,\n"), "{text}");
        assert!(text.contains("pressed UpArrow"), "{text}");
        assert!(is_unknown_key_error, "{unknown_key_error}");
        assert_eq!(
            unknown_key_error,
            "Unknown key name \"Hyper\"; see the description of `keys`."
        );
    });
}

#[test]
fn should_treat_blank_optional_fields_as_absent_and_report_source_in_path() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut texts = Vec::new();

        for arguments in [
            json!({ "code": "print 1", "path": "", "profile": "", "seed": " " }),
            json!({ "code": "print 1", "path": "main.src" }),
            json!({ "code": "", "path": null }),
            json!({ "path": "print(\"hi\")\nprint(\"there\")" }),
        ] {
            texts.push(client.call("run", arguments).await);
        }

        assert_eq!(
            texts,
            [
                ("The program completed.\n\nTerminal:\n1\n".to_owned(), false),
                (
                    "Provide exactly one of `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); `code` and `path` were given."
                        .to_owned(),
                    true
                ),
                (
                    "Provide exactly one of `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); none was given."
                        .to_owned(),
                    true
                ),
                (
                    "There is no file at `print(\"hi\")…`. Source code goes in `code`; `path` names a file."
                        .to_owned(),
                    true
                ),
            ]
        );
    });
}
