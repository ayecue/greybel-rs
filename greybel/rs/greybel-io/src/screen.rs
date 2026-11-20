use crate::types::Output;

pub trait Screen {
    fn show(&self, batch: &[Output]);

    /// See [`crate::Stdout::report_output_limit`].
    fn report_output_limit(&self, _discarded_units: usize) {}
}
