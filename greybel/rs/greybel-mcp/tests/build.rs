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
            code.contains("--- main.src\nimport_code(\"/root/lib/util.src\")"),
            "{code}"
        );
        assert!(code.contains("--- lib/util.src\nx=1"), "{code}");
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
    std::fs::write(folder.join("main.src"), "print(1)").expect("writes");

    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (code, is_error) = client.call("build", json!({ "path": entry })).await;

        assert!(!is_error, "{code}");
        assert!(code.contains("--- installer0.src\n"), "{code}");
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
