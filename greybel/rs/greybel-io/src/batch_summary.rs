use std::time::Duration;

/// What a terminal update carries besides its output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchSummary {
    /// The original print calls of the update.
    pub prints: Option<usize>,
    /// Whether the update replaces the terminal.
    pub is_replacement: Option<bool>,
    /// Interpreter time since the previous update, without time spent awaiting calls such as `wait` and input.
    pub work_time: Option<Duration>,
}
