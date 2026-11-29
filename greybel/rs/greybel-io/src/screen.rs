use crate::batch_summary::BatchSummary;
use crate::types::Output;

pub trait Screen {
    fn show(&self, batch: &[Output]);

    fn show_batch(&self, batch: &[Output], _summary: BatchSummary) {
        self.show(batch);
    }

    fn report_output_limit(&self, _discarded_units: usize) {}
}
