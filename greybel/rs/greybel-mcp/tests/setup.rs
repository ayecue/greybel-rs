//! Tests `game_setup_status`, `game_setup` and `update_check`.

use std::sync::Arc;

use greybel_mcp::ServerOptions;
use serde_json::{Value, json};

use crate::support::setup::{FakeGame, StaticRelease};
use crate::support::{Client, options, run};

#[test]
fn should_report_the_setup_of_a_game_without_changing_it() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);

    run(async {
        let mut client = Client::connect(options()).await;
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
fn should_set_the_port_and_remove_the_hook_of_a_game() {
    let game = FakeGame::new(&[
        "BepInEx/core/BepInEx.dll",
        "BepInEx/plugins/GreyHackMessageHook5.dll",
    ]);

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..options()
        })
        .await;
        let folder = game.path().to_string_lossy().into_owned();
        let (port, port_error) = client
            .call(
                "game_setup",
                json!({ "action": "set_port", "port": 7788, "game": folder }),
            )
            .await;
        let (removal, removal_error) = client
            .call(
                "game_setup",
                json!({ "action": "remove_hook", "game": folder }),
            )
            .await;
        let (missing, missing_error) = client
            .call(
                "game_setup",
                json!({ "action": "install_bepinex", "game": folder }),
            )
            .await;

        assert!(!port_error, "{port}");
        assert!(port.contains("\"port\": 7788"), "{port}");
        assert!(!removal_error, "{removal}");
        assert!(removal.contains("\"NoHook\": {}"), "{removal}");
        assert!(
            !game
                .path()
                .join("BepInEx/plugins/GreyHackMessageHook5.dll")
                .exists()
        );
        assert!(missing_error);
        assert_eq!(
            missing,
            "`install_bepinex` needs `bepinex`: 5 (stable, recommended) or 6 (beta)."
        );
    });
}

#[test]
fn should_report_a_newer_release() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            release_check: Some(Arc::new(StaticRelease {
                current: "0.2.0",
                newest: "0.3.0",
            })),
            ..options()
        })
        .await;
        let mut newest_client = Client::connect(ServerOptions {
            release_check: Some(Arc::new(StaticRelease {
                current: "0.3.0",
                newest: "0.3.0",
            })),
            ..options()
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
