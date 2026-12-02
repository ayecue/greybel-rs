use std::time::Duration;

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

    fn has_shown_output(&self) -> bool {
        false
    }

    /// Describes the terminal update carried by the following flush.
    fn report_output_batch(&self, _summary: BatchSummary) {}

    /// The interpreter starts awaiting a call; the time until `finish_wait` isn't work time.
    fn start_wait(&self) {}

    fn finish_wait(&self) {}

    /// From now on, updates carry only the work given to `report_work` instead of the time measured here, such as
    /// for a program Grey Hack runs.
    fn use_reported_work(&self) {}

    /// Work measured elsewhere for the next update; see `use_reported_work`.
    fn report_work(&self, _work: Duration) {}

    /// Grey Hack's output limit discards a batch's oldest UTF-16 units before display.
    fn report_output_limit(&self, _discarded_units: usize) {}
}
