use crate::types::Output;

pub trait Screen {
    fn show(&self, batch: &[Output]);

    fn report_output_limit(&self, _discarded_units: usize) {}
}
