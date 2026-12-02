use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchSummary {
    pub prints: Option<usize>,
    pub is_replacement: Option<bool>,
    /// Interpreter time since the previous update, without time spent awaiting calls such as `wait` and input.
    pub work_time: Option<Duration>,
}
