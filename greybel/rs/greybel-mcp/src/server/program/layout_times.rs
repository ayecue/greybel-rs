use std::time::Duration;

use greybel_runtime::protocol::GameLayout;

/// How long Grey Hack's terminal took to draw each output batch of an in-game run.
#[derive(Default)]
pub struct LayoutTimeList {
    layouts: Vec<GameLayout>,
}

impl LayoutTimeList {
    pub const fn new() -> Self {
        Self {
            layouts: Vec::new(),
        }
    }

    pub fn add(&mut self, layout: GameLayout) {
        self.layouts.push(layout);
    }

    /// The median, 90th percentile and longest drawing time, or `None` without measurements.
    pub fn format(&self) -> Option<String> {
        let longest = self
            .layouts
            .iter()
            .max_by_key(|layout| layout.layout_microseconds)?;
        let mut times: Vec<u64> = self
            .layouts
            .iter()
            .map(|layout| layout.layout_microseconds)
            .collect();

        times.sort_unstable();

        let percentile = |share: usize| times[(times.len() - 1) * share / 100];

        Some(format!(
            "Grey Hack's terminal drew {} output batches: median {}, 90th percentile {}, longest {} ({} characters at \
             {:.2} s). It draws on the game's main thread beside the running program, and output that arrives while it \
             draws waits for the next drawing.",
            times.len(),
            Self::format_time(percentile(50)),
            Self::format_time(percentile(90)),
            Self::format_time(longest.layout_microseconds),
            longest.character_count,
            Duration::from_micros(longest.time_microseconds).as_secs_f64()
        ))
    }

    fn format_time(microseconds: u64) -> String {
        format!(
            "{:.1} ms",
            Duration::from_micros(microseconds).as_secs_f64() * 1000.0
        )
    }
}
