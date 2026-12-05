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

    fn start_wait(&self) {}

    fn finish_wait(&self) {}

    fn use_external_work(&self) {}

    fn report_work(&self, _work: Duration) {}

    fn report_output_limit(&self, _discarded_units: usize) {}

    fn report_text_revision(&self, _original: &str) {}

    fn report_transaction(&self, _result: &TransactionResult) {}
}
