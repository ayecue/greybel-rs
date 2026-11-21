use crate::server::program::{ScreenCapture, ScreenPosition};

/// Where a session's previous reply ended in its terminal.
#[derive(Default)]
pub(super) struct OutputCursor {
    end: ScreenPosition,
}

impl OutputCursor {
    /// The output of `screen` appended since the previous reply, or the complete terminal after a clear or rewrite; moves
    /// the cursor to the end of `screen`.
    pub(super) fn take_new(&mut self, screen: &ScreenCapture) -> String {
        let section = match screen.text_after(self.end) {
            Some(new) if new.trim().is_empty() => String::new(),
            Some(new) => match screen.line_gap_after(self.end) {
                0 => format!("\n\nPrinted:\n{}", new.trim_start_matches('\n')),
                gap => format!(
                    "\n\nPrinted ({gap} earlier lines are no longer in the terminal):\n{}",
                    new.trim_start_matches('\n')
                ),
            },
            None => format!(
                "\n\nThe terminal was cleared or rewritten; it shows:\n{}",
                screen.plain.text()
            ),
        };

        self.end = screen.end();

        section
    }

    /// Whether the output of `screen` since the previous reply, or the complete terminal after a clear, contains `text`.
    pub(super) fn has_new(&self, screen: &ScreenCapture, text: &str) -> bool {
        screen
            .text_after(self.end)
            .unwrap_or_else(|| screen.plain.text())
            .contains(text)
    }
}
