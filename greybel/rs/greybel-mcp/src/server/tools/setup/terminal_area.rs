use std::fmt::Write as _;

use greyhack_message_hook_client::{Client, ClientOptions};

/// Grey Hack's terminal text area, measured by the running game's message hook.
pub struct TerminalAreaQuery {
    pub port: u16,
}

impl TerminalAreaQuery {
    pub async fn describe(&self) -> Option<String> {
        let client = Client::connect(ClientOptions {
            connect_attempts: 1,
            ..ClientOptions::with_port(self.port)
        })
        .await
        .ok()?;
        let report = client.terminal_size().await;

        client.shutdown().await;

        let report = report.ok()?;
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

        Some(text)
    }
}
