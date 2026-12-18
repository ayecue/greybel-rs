use crate::support::Project;

#[test]
fn should_call_an_mcp_tool_without_a_client() {
    let project = Project::new(&[]);
    let result = project.run(&["mcp", "call", "api_search", r#"{"query":"print"}"#], "");

    assert!(result.success(), "{}", result.stderr());
    assert!(result.stdout().contains("print"), "{}", result.stdout());

    let arguments = project.folder.join("arguments.json");

    std::fs::write(&arguments, r#"{"session":"1"}"#).expect("writes arguments");

    let failure = project.run(
        &[
            "mcp",
            "call",
            "session_wait",
            &format!("@{}", arguments.display()),
        ],
        "",
    );

    assert!(!failure.success());
    assert!(
        failure.stdout().contains("session ids are numbers"),
        "{}",
        failure.stdout()
    );
}

#[test]
fn should_accept_server_options_before_and_after_call() {
    let project = Project::new(&[]);
    let worlds = project.path("custom-worlds");
    let before = project.run(
        &[
            "mcp",
            "--worlds",
            &worlds.display().to_string(),
            "call",
            "api_search",
            r#"{"query":"print"}"#,
        ],
        "",
    );
    let after = project.run(
        &[
            "mcp",
            "call",
            "api_search",
            r#"{"query":"print"}"#,
            "--worlds",
            &worlds.display().to_string(),
            "--world-idle-timeout",
            "2",
            "--port",
            "12345",
            "--allow-game",
        ],
        "",
    );

    assert!(before.success(), "{}", before.stderr());
    assert!(after.success(), "{}", after.stderr());
}

#[test]
fn should_check_the_worlds_folder_of_the_worlds_option_in_the_doctor() {
    let project = Project::new(&[]);
    let variable_worlds = project.path("variable-worlds");
    let option_worlds = project.path("option-worlds");
    let result = project.run_in_machine_world(
        &[
            "mcp",
            "--worlds",
            &option_worlds.display().to_string(),
            "call",
            "doctor",
            &serde_json::json!({ "game": project.path("game") }).to_string(),
        ],
        &variable_worlds,
    );

    let worlds_detail = format!("the worlds folder {} (--worlds).", option_worlds.display());
    let report: serde_json::Value =
        serde_json::from_str(&result.stdout()).expect("the doctor's report is JSON");

    assert!(result.success(), "{}", result.stderr());
    assert!(
        report["checks"]
            .as_array()
            .expect("the report's checks")
            .iter()
            .filter_map(|check| check["detail"].as_str())
            .any(|detail| detail.contains(&worlds_detail)),
        "{}",
        result.stdout()
    );
}

#[test]
fn should_save_images_from_a_direct_tool_call() {
    let project = Project::new(&[]);
    let images = project.folder.join("images");
    let result = project.run(
        &[
            "mcp",
            "call",
            "run",
            r#"{"code":"print(\"hi\")","screenshot":true,"window_width":200,"window_height":100}"#,
            "--image-folder",
            &images.display().to_string(),
        ],
        "",
    );

    assert!(result.success(), "{}", result.stderr());

    let png = std::fs::read(images.join("image-1.png")).expect("saved image");

    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}
