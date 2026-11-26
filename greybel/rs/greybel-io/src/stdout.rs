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

    /// Grey Hack's output limit discards a batch's oldest UTF-16 units before display.
    fn report_output_limit(&self, _discarded_units: usize) {}
}
