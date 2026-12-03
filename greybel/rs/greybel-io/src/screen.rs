use greybel_terminal_extension::TransactionResult;

use crate::batch_summary::BatchSummary;
use crate::types::Output;

pub trait Screen {
    fn show(&self, batch: &[Output]);

    fn show_batch(&self, batch: &[Output], _summary: BatchSummary) {
        self.show(batch);
    }

    fn report_output_limit(&self, _discarded_units: usize) {}

    /// The program printed `original`; the next print is that text with a transaction's commands regrouped.
    fn report_regrouped_text(&self, _original: &str) {}

    fn report_transaction(&self, _result: &TransactionResult) {}
}
