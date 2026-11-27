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
                json!({ "code": "print(\"<color=#FF0000>red</color> plain\")", "report": "styles" }),
            )
            .await;

        assert!(
            text.ends_with("\n\nStyles:\nUnlisted lines are plain #00F0DD at 16.5px. Runs are separated by `|`: quoted text with the styles that differ from plain text, and layout tags where they start (`line-height=14px`) and end (`/line-height`).\n1: \"red\" #FF0000 | \" plain\""),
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
fn should_read_cases_from_a_file() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-cases-{}", std::process::id()));
    let list = folder.join("list.json");
    let request = folder.join("request.json");
    let misspelled = folder.join("misspelled.json");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(&list, r#"[{ "params": ["a"], "expected_output": "hi a" }]"#).expect("writes");
    std::fs::write(
        &request,
        r#"{ "cases": [{ "params": ["b"], "contains": ["hi b"] }] }"#,
    )
    .expect("writes");
    std::fs::write(&misspelled, r#"[{ "params": ["c"], "contain": ["hi c"] }]"#).expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut call = async |path: &std::path::Path, cases: serde_json::Value| {
            client
                .call(
                    "run_tests",
                    json!({
                        "code": "print(\"hi \" + params[0])",
                        "cases_path": path.display().to_string(),
                        "cases": cases,
                    }),
                )
                .await
                .0
        };

        let from_list = call(&list, json!([{ "params": ["z"], "contains": ["hi z"] }])).await;
        let from_request = call(&request, json!([])).await;
        let from_misspelled = call(&misspelled, json!([])).await;

        assert_eq!(
            (
                from_list.as_str(),
                from_request.as_str(),
                from_misspelled.starts_with(&format!(
                    "The cases of {} can't be read: unknown field `contain`",
                    misspelled.display()
                ))
            ),
            (
                "2 of 2 cases passed.\n\nPASS 1\nPASS 2",
                "1 of 1 cases passed.\n\nPASS 1",
                true
            ),
            "{from_misspelled}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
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

#[test]
fn should_summarize_the_terminal_and_save_the_screenshot() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-screenshot-{}", std::process::id()));
    let path = folder.join("frames/last.png");
    let _ = std::fs::remove_dir_all(&folder);

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run",
                json!({
                    "code": "print(\"ab<pos=0>cd\")",
                    "report": "summary",
                    "ignore_overlaps": true,
                    "screenshot_path": path.display().to_string()
                }),
            )
            .await;

        assert!(
            text.ends_with(&format!(
                "\n\nSummary:\n2 printed lines, shown as 2 terminal lines in 2 rows. The widest line has 4 visible \
                 characters; the most tag characters in one line are 7; 11 characters in total.\n\nNotes:\nSaved \
                 the screenshot to {}.",
                path.display()
            )),
            "{text}"
        );
        assert_eq!(
            std::fs::read(&path).expect("the screenshot").get(..8),
            Some(&b"\x89PNG\r\n\x1a\n"[..])
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_show_frames_and_performance() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for i in range(1, 4)\n  print(\"frame \" + i, true)\n  wait(0.3)\nend for";

        let sheet = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": { "count": 3 }, "performance": true }),
            )
            .await;
        let separate = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": { "every_seconds": 0.3, "separate": true } }),
            )
            .await;
        let sheet_text = sheet["content"][0]["text"].as_str().unwrap_or_default();
        let separate_text = separate["content"][0]["text"].as_str().unwrap_or_default();
        let image_count = |result: &serde_json::Value| {
            result["content"].as_array().map_or(0, |contents| {
                contents
                    .iter()
                    .filter(|content| content["type"] == "image")
                    .count()
            })
        };

        assert!(
            sheet_text.contains("\n\nPerformance:\nFrames: 5 in ")
                && sheet_text
                    .contains("\n\nFrames: 3 of 5, in one contact sheet, row by row: #1 0.0")
                && sheet_text.contains("\nFunctions by self time (")
                && sheet_text.contains("\n  native wait: 4 calls, self "),
            "{sheet_text}"
        );
        assert!(
            separate_text.contains("\n\nFrames: 5 of 5, one image each: #1 0.0"),
            "{separate_text}"
        );
        assert_eq!((image_count(&sheet), image_count(&separate)), (1, 5));
    });
}
