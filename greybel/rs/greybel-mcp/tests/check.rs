use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_resolve_absolute_imports_from_the_project_folder() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-check-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("src")).expect("creates the source folder");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "entries": ["src/main.src"] }"#,
    )
    .expect("writes the manifest");
    std::fs::write(
        folder.join("src/main.src"),
        "import_code(\"/src/lib.src\")\nprint(double(4))",
    )
    .expect("writes the entry");
    std::fs::write(
        folder.join("src/lib.src"),
        "double = function(n)\n  return n * 2\nend function",
    )
    .expect("writes the import");

    let entry = folder.join("src/main.src").display().to_string();
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path_result = client.call("check", json!({ "path": entry })).await;
        let project_result = client
            .call(
                "check",
                json!({ "project": project, "entry": "src/main.src" }),
            )
            .await;

        assert_eq!(path_result, ("No problems found.".to_owned(), false));
        assert_eq!(project_result, ("No problems found.".to_owned(), false));
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_an_imported_file_within_the_programs_that_import_it() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-check-program-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("src")).expect("creates the source folder");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "entries": ["src/main.src"] }"#,
    )
    .expect("writes the manifest");
    std::fs::write(
        folder.join("src/main.src"),
        "DATA = {}\nimport_code(\"/src/data.src\")\nimport_code(\"/src/draw.src\")\ndraw",
    )
    .expect("writes the entry");
    std::fs::write(folder.join("src/data.src"), "DATA.colors = [1, 2]").expect("writes the data");
    std::fs::write(
        folder.join("src/draw.src"),
        "draw = function\n  print(DATA.colors.len + missing)\nend function",
    )
    .expect("writes the import");
    std::fs::write(folder.join("src/other.src"), "x = 1").expect("writes another program");

    let draw = folder.join("src/draw.src").display().to_string();
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (draw_problems, _) = client.call("check", json!({ "path": draw })).await;
        let project_result = client.call("check", json!({ "project": project })).await;

        assert!(!draw_problems.contains("DATA"), "{draw_problems}");
        assert!(!draw_problems.contains("colors"), "{draw_problems}");
        assert!(draw_problems.contains("\"missing\""), "{draw_problems}");
        assert!(!draw_problems.contains("when run from"), "{draw_problems}");
        assert!(
            project_result.0.contains("draw.src:2:"),
            "{project_result:?}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_code_for_problems() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (problems, _) = client
            .call("check", json!({ "code": "x = 1\nif x then" }))
            .await;
        let (no_problems_text, _) = client.call("check", json!({ "code": "x = 1" })).await;
        let (error, is_error) = client.call("check", json!({})).await;

        assert!(problems.starts_with("code.src:2:"), "{problems}");
        assert!(problems.contains(": error: "), "{problems}");
        assert_eq!(no_problems_text, "No problems found.");
        assert!(is_error, "{error}");
    });
}
