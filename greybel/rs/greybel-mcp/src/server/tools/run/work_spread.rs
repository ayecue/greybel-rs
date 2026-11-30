use std::fmt::Write as _;
use std::time::Duration;

use super::GameEstimate;

/// Work-per-frame figures of repeated runs of one program: each figure's median across the runs and its range.
pub struct WorkSpread {
    estimates: Vec<GameEstimate>,
    run_count: usize,
}

impl WorkSpread {
    pub const MAX_RUN_COUNT: u8 = 10;
    pub const MIN_RUN_COUNT: u8 = 2;

    pub fn new(estimates: Vec<GameEstimate>, run_count: usize) -> Self {
        Self {
            estimates,
            run_count,
        }
    }

    pub fn format(&self) -> String {
        if self.estimates.is_empty() {
            return format!(
                "\nWork per frame over {} runs: none; the runs had no frames after the first.",
                self.run_count
            );
        }

        let mut text = format!(
            "\nWork per frame over {} runs ({} with frames after the first), as the median across runs \
             (lowest–highest):",
            self.run_count,
            self.estimates.len()
        );
        let names = ["median", "90th percentile", "max"];

        for (index, name) in names.into_iter().enumerate() {
            let mut values: Vec<Duration> = self
                .estimates
                .iter()
                .map(|estimate| estimate.figures()[index])
                .collect();

            values.sort_unstable();

            let middle = GameEstimate::to_milliseconds(values[values.len() / 2]);
            let lowest = GameEstimate::to_milliseconds(values[0]);
            let highest = GameEstimate::to_milliseconds(values[values.len() - 1]);
            let spread = if middle > 0.0 {
                (highest - lowest) / 2.0 / middle * 100.0
            } else {
                0.0
            };

            let _ = write!(
                text,
                "\n  {name}: {middle:.2} ms ({lowest:.2}–{highest:.2} ms, ±{spread:.0}% of the median)"
            );
        }

        text.push_str("\nThe other figures are from the first run.");

        text
    }
}
