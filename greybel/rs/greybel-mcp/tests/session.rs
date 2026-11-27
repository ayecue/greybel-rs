use greybel_documents::Uri;
use serde_json::json;

use crate::support::code::create_project_from_files;
use crate::support::session::{CLIENT_SOURCE, SERVER_SOURCE};
use crate::support::{Client, create_options, run};

#[test]
fn should_retain_variables_between_repl_evaluations() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (start, _) = client
            .call(
                "session_start",
                json!({ "kind": "repl", "code": "count = 5\nprint(\"ready\")" }),
            )
            .await;
        let (value, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "count + 1" }),
            )
            .await;
        let (printed_text, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "name = user_input(\"Name: \")\nprint(name + count)", "input": ["Ada"] }),
            )
            .await;
        let (final_value, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "twice = count * 2\nif twice > 5 then\n  twice = twice + 1\nend if\ntwice * 2" }),
            )
            .await;
        let (end, _) = client.call("session_end", json!({ "session": 1 })).await;
        let (after_end_error, is_error) = client
            .call("session_evaluate", json!({ "session": 1, "code": "count" }))
            .await;

        assert_eq!(
            (
                start.as_str(),
                value.as_str(),
                printed_text.as_str(),
                final_value.as_str(),
                end.as_str(),
                after_end_error.as_str(),
                is_error
            ),
            (
                "Session 1 is ready: evaluate code with session_evaluate.\n\nPrinted:\nready\n",
                "Value: 6 (number)",
                "Evaluated.\n\nPrinted:\nName: Ada\nAda5\n",
                "Value: 22 (number)",
                "Session 1 has ended. The program was terminated.\n\nTerminal:\nready\nName: Ada\nAda5\n",
                "There is no session 1; start one with session_start.",
                true
            )
        );
    });
}

#[test]
fn should_wait_for_program_input_requests() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "name = user_input(\"Name: \")\nsecret = user_input(\"Password: \", true)\nkey = user_input(\"Press a key\", false, true)\nprint(\"hi \" + name + \" \" + secret.len + \" \" + key)";

        let (start, _) = client.call("session_start", json!({ "code": code })).await;
        let (name, _) = client
            .call("session_input", json!({ "session": 1, "line": "Ada" }))
            .await;
        let (secret, _) = client
            .call("session_input", json!({ "session": 1, "line": "hunter2" }))
            .await;
        let (key, _) = client
            .call("session_input", json!({ "session": 1, "key": "x" }))
            .await;
        let (after_end_error, _) = client.call("session_wait", json!({ "session": 1 })).await;

        assert_eq!(
            (
                start.as_str(),
                name.as_str(),
                secret.as_str(),
                key.as_str(),
                after_end_error.as_str()
            ),
            (
                "Session 1 waits for a line of input after the prompt \"Name:\": send it with session_input `line`.\n\nPrinted:\nName: ",
                "Session 1 waits for a line of hidden input after the prompt \"Password:\", such as a password: send it with session_input `line`.\n\nPrinted:\nAda\nPassword: ",
                "Session 1 waits for a key press after the prompt \"Press a key\": send it with session_input `key`.\n\nPrinted:\n*******\nPress a key",
                "Session 1 has ended. The program completed.\n\nTerminal:\nName: Ada\nPassword: *******\nPress a keyx\nhi Ada 7 x\n",
                "There is no session 1; start one with session_start.",
            )
        );
    });
}

#[test]
fn should_poll_session_keys_during_execution() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "while true\n  key = poll_input\n  if key == \"q\" then break\n  if key != \"\" then print(\"got \" + key)\n  wait(0.1)\nend while\nprint(\"bye\")";

        let (start, _) = client
            .call(
                "session_start",
                json!({ "code": code, "wait_seconds": 0.5 }),
            )
            .await;
        let (first_input_reply, _) = client
            .call(
                "session_input",
                json!({ "session": 1, "key": "w", "wait_seconds": 0.5 }),
            )
            .await;
        let (quit_reply, _) = client
            .call(
                "session_input",
                json!({ "session": 1, "key": "q", "wait_seconds": 2 }),
            )
            .await;

        assert_eq!(
            (
                start.as_str(),
                first_input_reply.as_str(),
                quit_reply.as_str()
            ),
            (
                "Session 1 is running.",
                "Session 1 is running.\n\nPrinted:\ngot w\n",
                "Session 1 has ended. The program completed.\n\nTerminal:\ngot w\nbye\n",
            )
        );
    });
}

#[test]
fn should_stop_step_and_evaluate_in_a_debug_session() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "total = 0\nfor i in range(1, 3)\n  total = total + i\nend for\nprint(total)";

        let (start, _) = client
            .call(
                "session_start",
                json!({ "kind": "debug", "code": code, "breakpoints": [{ "line": 3, "condition": "i == 2" }], "watch": ["total * 10"] }),
            )
            .await;
        let (value, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "total + i" }),
            )
            .await;
        let (step, _) = client.call("session_step", json!({ "session": 1 })).await;
        let (cleared_text, _) = client
            .call(
                "session_breakpoints",
                json!({ "session": 1, "breakpoints": [] }),
            )
            .await;
        let (end, _) = client
            .call("session_continue", json!({ "session": 1 }))
            .await;

        assert_eq!(
            (
                start.as_str(),
                value.as_str(),
                step.as_str(),
                cleared_text.as_str(),
                end.as_str()
            ),
            (
                "Session 1 is stopped at code.src:3:3 (breakpoint).\n  Locals:\n    IS_GREYBEL = 1 (number)\n    params = [] (list)\n    total = 1 (number)\n    __i_idx = 1 (number)\n    i = 2 (number)\n  watch total * 10 = 10",
                "Value: 3 (number)",
                "Session 1 is stopped at code.src:3:3 (step).\n  Locals:\n    IS_GREYBEL = 1 (number)\n    params = [] (list)\n    total = 3 (number)\n    __i_idx = 2 (number)\n    i = 3 (number)\n  watch total * 10 = 30",
                "Session 1 has 0 breakpoints.",
                "Session 1 has ended. The program completed.\n\nTerminal:\n6\n",
            )
        );
    });
}

#[test]
fn should_pause_a_running_debug_session() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call(
                "session_start",
                json!({ "kind": "debug", "code": "count = 0\nwhile true\n  count = count + 1\nend while", "wait_seconds": 0.2 }),
            )
            .await;

        let (paused_text, _) = client.call("session_pause", json!({ "session": 1 })).await;
        let (count, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "count > 0" }),
            )
            .await;
        let (error, is_error) = client.call("session_step", json!({ "session": 2 })).await;

        assert!(
            paused_text.starts_with("Session 1 is stopped at code.src:"),
            "{paused_text}"
        );
        assert!(paused_text.contains("(pause)"), "{paused_text}");
        assert_eq!(
            (count.as_str(), error.as_str(), is_error),
            (
                "Value: 1 (number)",
                "There is no session 2; start one with session_start.",
                true
            )
        );
    });
}

#[test]
fn should_refuse_commands_the_state_does_not_allow() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call("session_start", json!({ "code": "user_input(\"Go? \")" }))
            .await;

        let (evaluate_error, is_evaluate_error) = client
            .call("session_evaluate", json!({ "session": 1, "code": "1" }))
            .await;
        let (pause_error, is_pause_error) =
            client.call("session_pause", json!({ "session": 1 })).await;
        let (both_inputs_error, is_both_inputs_error) = client
            .call(
                "session_input",
                json!({ "session": 1, "line": "y", "key": "y" }),
            )
            .await;
        let (game, is_game_error) = client
            .call(
                "session_start",
                json!({ "code": "print 1", "in_game": true }),
            )
            .await;

        assert_eq!(
            (
                evaluate_error.as_str(),
                is_evaluate_error,
                pause_error.as_str(),
                is_pause_error,
                both_inputs_error.as_str(),
                is_both_inputs_error,
                game.as_str(),
                is_game_error
            ),
            (
                "Code is evaluated where the program is stopped: at a breakpoint, a `debugger` statement or a pause, or at the end of a `repl` session's code. Session 1 is unchanged.",
                true,
                "Pausing requires a session of kind `debug`. Session 1 is unchanged.",
                true,
                "Provide exactly one of `line` and `key`. Session 1 is unchanged.",
                true,
                "This server doesn't run programs in the game; that needs a server started with `greybel mcp --allow-game`.",
                true
            )
        );
    });
}

#[test]
fn should_show_the_terminal_with_a_screenshot() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call(
                "session_start",
                json!({ "code": "print(\"<color=red>alert</color>\")\nuser_input(\"> \")" }),
            )
            .await;

        let result = client
            .call_for_result(
                "session_screen",
                json!({ "session": 1, "report": "styles", "screenshot": true }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert!(text.starts_with("Terminal:\nalert\n> "), "{text}");
        assert!(text.contains("Styles:"), "{text}");
        assert_eq!(result["content"][1]["mimeType"], "image/png");
    });
}

#[test]
fn should_prompt_the_user_through_elicitation() {
    run(async {
        let mut client = Client::connect_with_elicitation(
            create_options(),
            vec![
                json!({ "action": "accept", "content": { "input": "Ada" } }),
                json!({ "action": "decline" }),
            ],
        )
        .await;
        let code = "print(\"hi \" + user_input(\"Name: \"))\nuser_input(\"Again: \")";

        let (start, _) = client
            .call(
                "session_start",
                json!({ "code": code, "prompt_user": true }),
            )
            .await;

        assert_eq!(
            (start.as_str(), client.elicitation_messages.as_slice()),
            (
                "Session 1 waits for a line of input after the prompt \"Again:\": send it with session_input `line`.\nThe user declined to enter the program's input.\n\nPrinted:\nName: Ada\nhi Ada\nAgain: ",
                [
                    "The Grey Hack program requests input: Name:".to_owned(),
                    "The Grey Hack program requests input: Again:".to_owned()
                ]
                .as_slice()
            )
        );
    });
}

#[test]
fn should_report_unavailable_elicitation() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (start, _) = client
            .call(
                "session_start",
                json!({ "code": "user_input(\"Name: \")", "prompt_user": true }),
            )
            .await;

        assert_eq!(
            start,
            "Session 1 waits for a line of input after the prompt \"Name:\": send it with session_input `line`.\nThe user wasn't prompted: the MCP client doesn't support elicitation, so input goes through session_input.\n\nPrinted:\nName: "
        );
    });
}

#[test]
fn should_coordinate_a_group_of_sessions_in_the_world_of_their_seed() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call(
                "session_start",
                json!({ "code": SERVER_SOURCE, "group": "net", "wait_seconds": 0 }),
            )
            .await;

        let (ready_reply, _) = client
            .call(
                "session_wait",
                json!({ "group": "net", "until_output": "listening", "wait_seconds": 10 }),
            )
            .await;
        let (sent_text, _) = client
            .call(
                "session_start",
                json!({ "code": CLIENT_SOURCE, "group": "net", "wait_seconds": 10 }),
            )
            .await;
        let (list, _) = client.call("session_list", json!({})).await;
        let (received_text, _) = client
            .call(
                "session_wait",
                json!({ "session": 1, "until_output": "got", "wait_seconds": 10 }),
            )
            .await;
        let (ended_text, _) = client
            .call("session_wait", json!({ "session": 1, "wait_seconds": 10 }))
            .await;
        let (empty_list, _) = client.call("session_list", json!({ "group": "net" })).await;

        assert_eq!(
            (
                ready_reply.as_str(),
                sent_text.as_str(),
                list.as_str(),
                received_text.as_str(),
                ended_text.as_str(),
                empty_list.as_str()
            ),
            (
                "Session 1 is running.\n\nPrinted:\nlistening\n",
                "Session 2 has ended. The program completed.\n\nTerminal:\nsent\n",
                "Session 1 (run, group net, code.src) is running.",
                "Session 1 is running.\n\nPrinted:\ngot hi\n",
                "Session 1 has ended. The program completed.\n\nTerminal:\nlistening\ngot hi\n",
                "No sessions are open."
            )
        );
    });
}

#[test]
fn should_start_every_entry_of_a_project_in_one_group() {
    run(async {
        let folder = create_project_from_files(
            "sessions",
            &[
                ("greybel.json", r#"{ "entries": ["a.src", "b.src"] }"#),
                ("a.src", "user_input(\"A? \")"),
                ("b.src", "user_input(\"B? \")"),
            ],
        );
        let mut client = Client::connect(create_options()).await;

        let (start, _) = client
            .call(
                "session_start",
                json!({ "project": folder.display().to_string(), "all_entries": true }),
            )
            .await;
        let (list, _) = client.call("session_list", json!({})).await;
        let group = format!("greybel-mcp-project-sessions-{}", std::process::id());
        let (end, _) = client.call("session_end", json!({ "group": group })).await;

        assert!(
            start.starts_with("Session 1 waits for a line of input"),
            "{start}"
        );
        assert!(
            start.contains("\n\nSession 2 waits for a line of input"),
            "{start}"
        );
        assert_eq!(
            list,
            format!(
                "Session 1 (run, group {group}, {a}) waits for a line of input after the prompt \"A?\": send it with session_input `line`.\nSession 2 (run, group {group}, {b}) waits for a line of input after the prompt \"B?\": send it with session_input `line`.",
                a = Uri::file(&folder.join("a.src").to_string_lossy()).label(),
                b = Uri::file(&folder.join("b.src").to_string_lossy()).label()
            )
        );
        assert_eq!(
            end,
            "Session 1 has ended. The program was terminated.\n\nTerminal:\nA? \n\nSession 2 has ended. The program was terminated.\n\nTerminal:\nB? "
        );
    });
}

#[test]
fn should_retain_the_latest_lines_of_a_long_output() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call(
                "session_start",
                json!({ "code": "for i in range(1, 10005)\n  print(i)\nend for\nuser_input(\"done?\")", "wait_seconds": 30 }),
            )
            .await;

        let (screen, _) = client.call("session_screen", json!({ "session": 1 })).await;
        let lines: Vec<&str> = screen.lines().collect();

        client.call("session_end", json!({ "session": 1 })).await;

        assert_eq!(
            lines[0],
            "Terminal (the latest 10000 lines; 6 earlier lines were removed):"
        );
        assert_eq!((lines[1], lines[10000]), ("7", "done?"));
    });
}

#[test]
fn should_stream_the_terminal_and_show_frames_since_the_previous_screen() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for i in range(1, 30)\n  print(\"frame \" + i, true)\n  wait(0.1)\nend for";

        let start = client
            .call_for_result(
                "session_start",
                json!({ "code": code, "stream": true, "wait_seconds": 0.5 }),
            )
            .await;
        let start = start["content"][1]["text"].as_str().unwrap_or_default();
        let url = start
            .split_whitespace()
            .find(|word| word.starts_with("http://127.0.0.1:") && word.ends_with("/:"))
            .expect("the stream address")
            .trim_end_matches(':')
            .to_owned();
        let address = url
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_owned();
        let video = tokio::spawn(async move {
            let mut stream = tokio::net::TcpStream::connect(address)
                .await
                .expect("connects");
            let mut response = Vec::new();

            tokio::io::AsyncWriteExt::write_all(&mut stream, b"GET /stream.y4m HTTP/1.1\r\n\r\n")
                .await
                .expect("writes");
            tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut response)
                .await
                .expect("reads");

            response
        });
        let first = client
            .call_for_result(
                "session_screen",
                json!({ "session": 1, "frames": { "count": 2 } }),
            )
            .await;
        let second = client
            .call_for_result(
                "session_screen",
                json!({ "session": 1, "frames": { "count": 2 } }),
            )
            .await;

        client.call("session_end", json!({ "session": 1 })).await;

        let video = video.await.expect("a response");
        let video = String::from_utf8_lossy(&video[..video.len().min(400)]).into_owned();
        let first_text = first["content"][0]["text"].as_str().unwrap_or_default();
        let second_text = second["content"][0]["text"].as_str().unwrap_or_default();

        assert!(first_text.contains("\n\nFrames: 2 of "), "{first_text}");
        assert!(
            first_text.contains(" #1 ") && !second_text.contains(" #1 "),
            "{first_text}\n{second_text}"
        );
        assert!(
            video.contains("Transfer-Encoding: chunked")
                && video.contains(
                    "\r\nYUV4MPEG2 W1000 H600 F10:1 Ip A1:1 C420jpeg\n\r\nDBBA6\r\nFRAME\n"
                ),
            "{video}"
        );
    });
}
