use std::fmt::Write as _;

use greybel_terminal_extension::CanvasLayer;

use super::command_log::CommandLog;

/// How a run used Greybel's terminal extension, for `performance` and `commands`.
#[derive(Debug, Clone, Default)]
pub struct ExtensionUse {
    pub has_command_lines: bool,
    /// Bytes of canvas buffers and images at the end of the run.
    pub memory: usize,
    /// Terminal updates over Grey Hack's 160,000 characters that contained command lines.
    pub overfull_update_count: usize,
    pub command_log: CommandLog,
}

impl ExtensionUse {
    const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;

    pub fn format(&self) -> String {
        if !self.has_command_lines {
            return String::new();
        }

        #[expect(
            clippy::cast_precision_loss,
            reason = "Byte counts up to 16 MiB are exact in f64"
        )]
        let mut text = format!(
            "\nCanvas and image buffers: {:.1} MB of {:.1} MB at the end (images use 4 bytes per pixel, a canvas 8 for \
             its hidden and shown buffer; Grey Hack's message hook has the same limit).",
            self.memory as f64 / Self::BYTES_PER_MEGABYTE,
            CanvasLayer::MEMORY_LIMIT as f64 / Self::BYTES_PER_MEGABYTE
        );

        if self.overfull_update_count > 0 {
            let _ = write!(
                text,
                "\nTerminal updates over Grey Hack's 160,000 characters that contained command lines: {}. Grey Hack drops \
                 the oldest lines of such an update, command lines included, so their drawing never happens; `wait` \
                 between large prints, as `greybel.flush` does past `greybel.UPDATE_LIMIT` characters of queued \
                 commands.",
                self.overfull_update_count
            );
        }

        text
    }
}
