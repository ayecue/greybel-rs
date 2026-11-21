//! Tests naming the program of a tool by `project` and `entry`.

use serde_json::json;

use crate::support::code::project_with;
use crate::support::project::MANIFEST;
use crate::support::{Client, options, run};

#[test]
fn should_run_the_chosen_entry_of_a_project() {
    run(async {
        let folder = project_with(
            "entries",
            &[
                ("greybel.json", MANIFEST),
                ("src/server.src", "print(\"server\")"),
                ("src/client.src", "print(\"client\")"),
            ],
        );
        let project = folder.display().to_string();
        let mut client = Client::connect(options()).await;

        let (by_name, _) = client
            .call("run", json!({ "project": project, "entry": "client.src" }))
            .await;
        let (as_listed, _) = client
            .call(
                "run",
                json!({ "project": project, "entry": "src/server.src" }),
            )
            .await;
        let (choice, choice_failed) = client.call("run", json!({ "project": project })).await;
        let (unknown, unknown_failed) = client
            .call("run", json!({ "project": project, "entry": "admin.src" }))
            .await;
        let (entry_without_project, entry_without_project_failed) = client
            .call("run", json!({ "code": "print 1", "entry": "client.src" }))
            .await;
        let manifest = folder.join("greybel.json").display().to_string();

        assert_eq!(
            (
                by_name.as_str(),
                as_listed.as_str(),
                choice,
                choice_failed,
                unknown,
                unknown_failed,
                entry_without_project.as_str(),
                entry_without_project_failed
            ),
            (
                "The program completed.\n\nTerminal:\nclient\n",
                "The program completed.\n\nTerminal:\nserver\n",
                format!(
                    "{manifest} has several `entries`; choose one with `entry`: src/server.src, src/client.src."
                ),
                true,
                format!(
                    "{manifest} has no entry `admin.src`; its `entries` are src/server.src, src/client.src."
                ),
                true,
                "`entry` selects an entry of a `project`; give `project` too or use `path`.",
                true
            )
        );
    });
}

#[test]
fn should_build_every_entry_of_a_project() {
    run(async {
        let folder = project_with(
            "build",
            &[
                ("greybel.json", MANIFEST),
                ("src/server.src", "print(\"server\")"),
                ("src/client.src", "print(\"client\")"),
            ],
        );
        let mut client = Client::connect(options()).await;

        let (built, failed) = client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "installer": false }),
            )
            .await;
        let (refused, refused_failed) = client.call("build", json!({ "code": "print 1" })).await;

        assert!(!failed, "{built}");
        assert!(
            built.contains("server.src") && built.contains("client.src"),
            "{built}"
        );
        assert_eq!(
            (refused.as_str(), refused_failed),
            (
                "This tool takes a file: give `path` or `project` instead of `code`.",
                true
            )
        );
    });
}
