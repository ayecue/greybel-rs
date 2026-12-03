use std::fmt::Write as _;

use greyhack_message_hook_client::protocol::greyhack::TerminalSizeReportRpc;
use greyhack_message_hook_client::{Client, ClientOptions};

pub struct GameProbe {
    pub port: u16,
}

pub struct GameProbeReport {
    pub port: u16,
    pub connection_text: String,
    pub terminal_area_text: Option<String>,
}

impl GameProbe {
    /// Whether a single-player game answers on the port, so in-game runs can start.
    pub async fn is_reachable(&self) -> bool {
        let Ok(client) = Client::connect(ClientOptions {
            connect_attempts: 1,
            ..ClientOptions::with_port(self.port)
        })
        .await
        else {
            return false;
        };
        let status = client.health_check().await;

        client.shutdown().await;

        status.is_ok_and(|status| status.has_player_client && status.is_single_player)
    }

    pub async fn probe(&self) -> GameProbeReport {
        let client = match Client::connect(ClientOptions {
            connect_attempts: 1,
            ..ClientOptions::with_port(self.port)
        })
        .await
        {
            Ok(client) => client,
            Err(error) => {
                return GameProbeReport {
                    port: self.port,
                    connection_text: format!(
                        "In-game runs connect to the message hook on port {}, the port this server was started with \
                         (`--port`); nothing responds there: {error}. Start Grey Hack's single-player game with the \
                         hook on that port.",
                        self.port
                    ),
                    terminal_area_text: None,
                };
            }
        };
        let report = client.terminal_size().await;

        client.shutdown().await;

        GameProbeReport {
            port: self.port,
            connection_text: format!(
                "In-game runs connect to the message hook on port {}, the port this server was started with \
                 (`--port`); it responds.",
                self.port
            ),
            terminal_area_text: report
                .ok()
                .map(|report| Self::describe_terminal_area(&report)),
        }
    }

    fn describe_terminal_area(report: &TerminalSizeReportRpc) -> String {
        let mut text = format!(
            "Grey Hack's terminal text area in UI pixels, the unit of `window_width` and `window_height`: a new \
             window {} x {}",
            report.default_width, report.default_height
        );

        if report.maximized_width > 0 {
            let _ = write!(
                text,
                ", maximised on this screen {} x {}",
                report.maximized_width, report.maximized_height
            );
        }

        if report.open_width > 0 {
            let _ = write!(
                text,
                ", the largest open terminal {} x {}",
                report.open_width, report.open_height
            );
        }

        text.push('.');

        text
    }
}
