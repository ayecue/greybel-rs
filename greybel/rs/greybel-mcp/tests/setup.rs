use std::sync::Arc;

use greybel_mcp::ServerOptions;
use greybel_test_support::port::UnusedPort;
use serde_json::{Value, json};

use crate::support::setup::{FakeGame, StaticRelease};
use crate::support::{Client, create_options, run};

#[test]
fn should_report_the_setup_of_a_game_without_changing_it() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "game_setup_status",
                json!({ "game": game.path().to_string_lossy() }),
            )
            .await;
        let report: Value = serde_json::from_str(&text).expect("JSON");

        assert!(!is_error, "{text}");
        assert_eq!(report["status"]["bepinex"]["major"], "Stable");
        assert_eq!(
            report["status"]["readiness"],
            serde_json::json!({ "NoHook": {} })
        );
        assert_eq!(
            report["readinessText"],
            "Not ready: the message hook isn't installed."
        );
        assert_eq!(
            report["mcpGameAccessText"],
            "This MCP server runs programs only in the simulated world: `run` with `in_game` and `import` need a server started with `greybel mcp --allow-game`."
        );
    });
}

#[test]
fn should_name_the_port_in_game_runs_use_and_whether_it_responds() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);
    let port = UnusedPort::find();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port,
            ..create_options()
        })
        .await;
        let (text, _) = client
            .call(
                "game_setup_status",
                json!({ "game": game.path().to_string_lossy() }),
            )
            .await;
        let report: Value = serde_json::from_str(&text).expect("JSON");
        let game_text = report["mcpGameText"].as_str().unwrap_or_default();

        assert!(
            game_text.starts_with(&format!(
                "In-game runs connect to the message hook on port {port}, the port this server was started with \
                 (`--port`); nothing responds there:"
            )),
            "{text}"
        );
        assert!(report.get("mcpGameAccessText").is_none(), "{text}");
    });
}

#[test]
fn should_set_the_port_and_remove_the_hook_of_a_game() {
    let game = FakeGame::new(&[
        "BepInEx/core/BepInEx.dll",
        "BepInEx/plugins/GreyHackMessageHook5.dll",
    ]);

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let folder = game.path().to_string_lossy().into_owned();
        let (port, is_port_error) = client
            .call(
                "game_setup",
                json!({ "action": "set_port", "port": 7788, "game": folder }),
            )
            .await;
        let (removal, is_removal_error) = client
            .call(
                "game_setup",
                json!({ "action": "remove_hook", "game": folder }),
            )
            .await;
        let (missing_bepinex_error, is_missing_bepinex_error) = client
            .call(
                "game_setup",
                json!({ "action": "install_bepinex", "game": folder }),
            )
            .await;

        assert!(!is_port_error, "{port}");
        assert!(port.contains("\"port\": 7788"), "{port}");
        assert!(!is_removal_error, "{removal}");
        assert!(removal.contains("\"NoHook\": {}"), "{removal}");
        assert!(
            !game
                .path()
                .join("BepInEx/plugins/GreyHackMessageHook5.dll")
                .exists()
        );
        assert!(is_missing_bepinex_error);
        assert_eq!(
            missing_bepinex_error,
            "`install_bepinex` needs `bepinex`: 5 (stable, recommended) or 6 (beta)."
        );
    });
}

#[test]
fn should_report_a_newer_release() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            release_check: Some(Arc::new(StaticRelease {
                current_version: "0.2.0",
                newest_version: "0.3.0",
            })),
            ..create_options()
        })
        .await;
        let mut newest_client = Client::connect(ServerOptions {
            release_check: Some(Arc::new(StaticRelease {
                current_version: "0.3.0",
                newest_version: "0.3.0",
            })),
            ..create_options()
        })
        .await;

        assert_eq!(
            client.call("update_check", json!({})).await,
            (
                "greybel 0.3.0 is available; this is 0.2.0. Run `greybel update`, then restart the MCP server."
                    .to_owned(),
                false
            )
        );
        assert_eq!(
            newest_client.call("update_check", json!({})).await,
            ("greybel 0.3.0 is the newest version.".to_owned(), false)
        );
    });
}
