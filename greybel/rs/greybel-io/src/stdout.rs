use std::time::Duration;

use greybel_terminal_extension::TransactionResult;

use crate::batch_summary::BatchSummary;
use crate::types::PrintOptions;

impl PrintOptions {
    pub const OPEN_LINE: Self = Self {
        new_line: false,
        replace: false,
    };
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            new_line: true,
            replace: false,
        }
    }
}

pub trait Stdout {
    fn print(&self, text: &str, options: PrintOptions);

    /// Sends one terminal update through buffered outputs without splitting it at their time interval.
    fn print_batch(&self, lines: &[String], is_replacement: bool) {
        if is_replacement {
            self.clear();
        }

        self.print(&lines.join("\n"), PrintOptions::default());
        self.flush();
    }

    fn clear(&self);

    fn flush(&self) {}

    fn flush_if_due(&self) {}

    fn has_output_batch(&self) -> bool {
        false
    }

    fn report_output_batch(&self, _summary: BatchSummary) {}

    /// The interpreter starts awaiting a call; the time until `finish_wait` isn't work time.
    fn start_wait(&self) {}

    fn finish_wait(&self) {}

    fn use_external_work(&self) {}

    /// Adds external work to the next update.
    fn report_work(&self, _work: Duration) {}

    /// Grey Hack's output limit discards a batch's oldest UTF-16 units before display.
    fn report_output_limit(&self, _discarded_units: usize) {}

    /// The program printed `original`; the next print is that text with the commands of terminal-extension
    /// transactions moved to their `Commit`.
    fn report_regrouped_text(&self, _original: &str) {}

    /// A terminal-extension transaction ended.
    fn report_transaction(&self, _result: &TransactionResult) {}
}
