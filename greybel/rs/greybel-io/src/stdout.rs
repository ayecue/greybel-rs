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

    fn clear(&self);

    fn flush(&self) {}

    fn flush_if_due(&self) {}

    /// Reports that Grey Hack's output limit discarded the oldest `excess_units` UTF-16 units of a batch before
    /// it reached the terminal.
    fn report_output_limit(&self, _discarded_units: usize) {}
}
