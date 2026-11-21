use serde_json::json;

use crate::support::code::project_with;
use crate::support::{Client, options, run};

#[test]
fn should_name_the_source_line_of_a_built_line() {
    run(async {
        let folder = project_with(
            "source-position",
            &[
                (
                    "greybel.json",
                    r#"{ "entries": ["main.src"], "build": { "output": "out" } }"#,
                ),
                ("main.src", "#include \"lib.src\"\nprint(\"from main\")"),
                (
                    "lib.src",
                    "greet = function\n  print(\"from lib\")\nend function",
                ),
            ],
        );
        let mut client = Client::connect(options()).await;
        let output = folder.join("out");

        client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "output": output.display().to_string(), "installer": false }),
            )
            .await;

        let built = std::fs::read_to_string(output.join("main.src")).expect("the built file");
        let index = built
            .lines()
            .position(|line| line.contains("from lib"))
            .expect("the lib line");
        let line = u32::try_from(index).expect("a line number") + 1;
        let (local, _) = client
            .call(
                "source_position",
                json!({ "file": output.join("main.src").display().to_string(), "line": line }),
            )
            .await;
        let (in_game, _) = client
            .call(
                "source_position",
                json!({ "file": "/root/main.src", "line": line, "output": output.display().to_string() }),
            )
            .await;
        let (unknown, unknown_failed) = client
            .call(
                "source_position",
                json!({ "file": "/root/other.src", "line": 1, "output": output.display().to_string() }),
            )
            .await;
        let (missing, missing_failed) = client
            .call("source_position", json!({ "file": "/root/main.src", "line": 1, "output": folder.display().to_string() }))
            .await;
        let lib = folder.join("lib.src").display().to_string();

        assert_eq!(
            (local, in_game, unknown, unknown_failed, missing, missing_failed),
            (
                format!("Line {line} of main.src comes from {lib}:2.\n\n  print(\"from lib\")"),
                format!("Line {line} of main.src comes from {lib}:2.\n\n  print(\"from lib\")"),
                format!("The build in {} has no file /root/other.src; its files are main.src.", output.display()),
                true,
                "No `.greybel-source-maps.json` was found for /root/main.src: build with `build` and `output`, or give the build's `output` folder.".to_owned(),
                true
            )
        );
    });
}

#[test]
fn should_skip_the_source_map_index_when_importing() {
    assert!(greybel_builder::SourceMapIndex::is_index_file(
        "file:///home/me/out/.greybel-source-maps.json"
    ));
    assert!(!greybel_builder::SourceMapIndex::is_index_file(
        "file:///home/me/out/main.src"
    ));
}
