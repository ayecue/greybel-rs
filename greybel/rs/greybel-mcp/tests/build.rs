use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_build_a_file_with_what_it_imports_as_its_greybel_json_says() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("lib")).expect("creates the folder");
    std::fs::write(
        folder.join("main.src"),
        "import_code(\"lib/util.src\")\nprint(1)",
    )
    .expect("writes");
    std::fs::write(folder.join("lib/util.src"), "x = 1").expect("writes");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "build": { "autoCompile": false, "installer": { "active": false } } }"#,
    )
    .expect("writes");

    let entry = folder.join("main.src").display().to_string();
    let output = folder.join("out");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (code, _) = client.call("build", json!({ "path": entry })).await;
        let (written_text, is_error) = client
            .call(
                "build",
                json!({ "path": entry, "output": output.display().to_string() }),
            )
            .await;

        assert!(
            code.contains("--- main.src (") && code.contains("import_code(\"/root/lib/util.src\")"),
            "{code}"
        );
        assert!(
            code.contains("--- lib/util.src (3 of 160,000 characters)\nx=1"),
            "{code}"
        );
        assert!(
            code.contains("In-game folder: /root. `import_code` paths use it."),
            "{code}"
        );
        assert!(!is_error, "{written_text}");
        assert_eq!(
            std::fs::read_to_string(output.join("lib/util.src")).expect("built"),
            "x=1"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_write_installers_that_compile_the_build_by_default() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-installer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(folder.join("main.src"), "import_code(\"lib.src\")").expect("writes");
    std::fs::write(folder.join("lib.src"), "print(1)").expect("writes");

    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (code, is_error) = client.call("build", json!({ "path": entry })).await;
        let (second_code, is_second_error) = client.call("build", json!({ "path": entry })).await;

        assert!(!is_error, "{code}");
        assert!(!is_second_error, "{second_code}");
        assert!(code.contains("--- installer0.src ("), "{code}");
        assert!(code.contains("of 160,000 characters)"), "{code}");

        let read_destination = |text: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix("In-game folder: "))
                .and_then(|line| line.split(" (").next())
                .expect("the in-game folder")
                .to_owned()
        };
        let destination = read_destination(&code);
        let second_destination = read_destination(&second_code);

        assert!(destination.starts_with("/root/"), "{code}");
        assert_eq!(destination, second_destination, "{code}\n{second_code}");
        assert!(
            code.contains("generated resource folder for auto-compile"),
            "{code}"
        );
        assert!(
            code.contains(&format!("import_code(\"{destination}/lib.src\")")),
            "{code}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_build_with_the_settings_of_a_profile() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("lib")).expect("creates the folder");
    std::fs::write(folder.join("main.src"), "import_code(\"lib/util.src\")").expect("writes");
    std::fs::write(folder.join("lib/util.src"), "x = 1").expect("writes");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{
            "build": { "autoCompile": false, "installer": { "active": false } },
            "profiles": { "home": { "build": { "ingameDirectory": "/home/user/" } } }
        }"#,
    )
    .expect("writes");

    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (code, _) = client
            .call("build", json!({ "path": entry, "profile": "home" }))
            .await;
        let (error, is_error) = client
            .call("build", json!({ "path": entry, "profile": "staging" }))
            .await;

        assert!(
            code.contains("import_code(\"/home/user/lib/util.src\")"),
            "{code}"
        );
        assert!(is_error, "{error}");
        assert!(
            error.contains("the project has no profile \"staging\""),
            "{error}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_split_a_single_file_build_with_request_settings() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-split-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(
        folder.join("main.src"),
        "print(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\")\n".repeat(30),
    )
    .expect("writes the entry");

    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (code, is_error) = client
            .call(
                "build",
                json!({
                    "path": entry,
                    "installer": false,
                    "split": { "active": true, "maxChars": 1000 }
                }),
            )
            .await;

        assert!(!is_error, "{code}");
        assert!(code.contains("--- main.1.src ("), "{code}");
        assert!(code.contains("--- main.2.src ("), "{code}");
        assert!(code.contains("/main.2.src\")"), "{code}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_warn_about_files_longer_than_the_game_saves() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-size-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(
        folder.join("main.src"),
        format!("print(\"{}\")", "a".repeat(170_000)),
    )
    .expect("writes");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "build": { "installer": { "active": false } } }"#,
    )
    .expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "build",
                json!({ "path": folder.join("main.src").display().to_string(), "output": folder.join("out").display().to_string() }),
            )
            .await;

        assert!(
            text.starts_with("Warning: main.src has 170,009 characters; Grey Hack saves at most 160,000 per file."),
            "{text}"
        );
    });
}

#[test]
fn should_write_a_large_build_without_output_to_a_temporary_folder() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-large-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(
        folder.join("main.src"),
        format!("print(\"{}\")", "a".repeat(30_000)),
    )
    .expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "build",
                json!({ "path": folder.join("main.src").display().to_string() }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("so it went to a temporary folder"), "{text}");
        assert!(!text.contains(&"a".repeat(100)), "{text}");
    });
}

#[test]
fn should_sum_up_assets_and_installers_unless_asked_to_list_them() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-asset-summary-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    for (path, text) in [
        ("main.src", "print(1)"),
        ("data/a.txt", "aaa"),
        ("data/b.txt", "bbbbb"),
        (
            "greybel.json",
            r#"{ "entries": ["main.src"], "build": { "assets": { "files": ["data/*.txt"] } } }"#,
        ),
    ] {
        let file = folder.join(path);

        std::fs::create_dir_all(file.parent().expect("a folder")).expect("creates the folder");
        std::fs::write(file, text).expect("writes");
    }

    run(async {
        let mut client = Client::connect(create_options()).await;
        let output = folder.join("out").display().to_string();
        let (summary, _) = client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "output": output }),
            )
            .await;
        let (listing, _) = client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "output": output, "list_files": true }),
            )
            .await;

        assert!(
            summary.contains(
                "Assets: 2 file(s), 8 characters, copied unchanged to /root/assets/, keeping their paths relative to \
                 the project. For example data/a.txt is /root/assets/data/a.txt"
            ),
            "{summary}"
        );
        assert!(
            summary.contains("The largest is data/b.txt with 5 of 160,000 characters"),
            "{summary}"
        );
        assert!(summary.contains("installer script(s) to"), "{summary}");
        assert!(
            summary.contains(
                "Environment (build values of #envar and #if): ASSET_FOLDER = \"/root/assets/\"."
            ),
            "{summary}"
        );
        assert!(!summary.contains("\n  data/a.txt"), "{summary}");
        assert!(
            listing.contains("\n  data/a.txt (3 of 160,000 characters)"),
            "{listing}"
        );
    });
}

#[test]
fn should_build_the_project_of_the_current_folder_without_a_source() {
    let folder = crate::support::code::create_project_from_files(
        "current-folder",
        &[
            ("greybel.json", r#"{ "entries": ["main.src"] }"#),
            ("main.src", "print(\"current\")"),
        ],
    );

    std::env::set_current_dir(&folder).expect("enters the project folder");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client.call("build", json!({})).await;

        assert!(!is_error, "{text}");
        assert!(text.contains("print(\"current\")"), "{text}");
    });
}
