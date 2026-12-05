use greybel_mcp::ServerOptions;
use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::Game;

use super::{create_options, run};

/// Runs `test` with server options for a single-player game copy that draws offscreen.
pub fn run_with_game<F: Future<Output = ()>>(test: impl FnOnce(ServerOptions) -> F) {
    run(async {
        let (game, client) = Game::start_with_display_and_player(
            env!("CARGO_TARGET_TMPDIR"),
            GameDisplay::Offscreen,
        )
        .await;

        client.shutdown().await;
        test(ServerOptions {
            allow_game: true,
            port: game.port(),
            ..create_options()
        })
        .await;
    });
}
