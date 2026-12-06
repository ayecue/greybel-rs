#[cfg(feature = "game")]
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
#[cfg(feature = "game")]
use greyhack_message_hook_client::{ClientOptions, HookConnection};

use crate::protocol::{BuildFailure, GameSession};

#[derive(Default)]
pub struct GameProbe {
    #[cfg(feature = "game")]
    connection: Option<HookConnection>,
}

impl GameProbe {
    #[cfg_attr(
        not(feature = "game"),
        expect(
            clippy::unused_async,
            reason = "awaits the message hook with the feature `game`"
        )
    )]
    pub async fn check(&mut self, port: u16) -> Result<GameSession, BuildFailure> {
        #[cfg(feature = "game")]
        {
            let connection = match self.connection.take() {
                Some(mut connection)
                    if connection.port() == port && connection.client().is_connected() =>
                {
                    connection.check().await?;

                    connection
                }
                previous => {
                    if let Some(connection) = previous {
                        connection.shutdown().await;
                    }

                    HookConnection::open(ClientOptions {
                        connect_attempts: 1,
                        request_timeout: std::time::Duration::from_secs(3),
                        ..ClientOptions::with_port(port)
                    })
                    .await?
                }
            };
            let status = connection.status();
            let session = GameSession {
                hook_version: status.plugin_version.to_string(),
                target_hook_version: PLUGIN_VERSION.to_owned(),
                game_version: status.game_version.to_string(),
                has_player: status.has_player_client,
                is_single_player: status.is_single_player,
            };

            self.connection = Some(connection);

            Ok(session)
        }

        #[cfg(not(feature = "game"))]
        {
            let _ = port;

            Err(BuildFailure::Unavailable)
        }
    }
}
