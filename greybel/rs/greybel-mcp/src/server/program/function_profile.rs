use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::ProfileReport;

use crate::server::request::Location;

/// The runtime's function profile of a run, sorted by self time, as text rows.
pub struct FunctionProfileTable {
    rows: Vec<String>,
}

impl FunctionProfileTable {
    const ROW_LIMIT: usize = 15;

    pub fn new(report: &ProfileReport<'_>) -> Self {
        let rows = report
            .functions
            .iter()
            .map(|function| {
                let place = function
                    .location
                    .as_ref()
                    .map(|location| {
                        format!(
                            " at {}",
                            Location {
                                uri: &location.uri,
                                line: location.line,
                                character: location.character,
                            }
                        )
                    })
                    .unwrap_or_default();

                format!(
                    "{}{place}: {} calls, self {}, total {}, waiting {}",
                    function.name,
                    function.calls,
                    Self::format_microseconds(function.self_microseconds),
                    Self::format_microseconds(function.total_microseconds),
                    Self::format_microseconds(function.wait_microseconds)
                )
            })
            .collect();

        Self { rows }
    }

    pub fn format(&self) -> String {
        let mut text = format!(
            "Functions by self time (total includes called functions; waiting is time in `wait`, `user_input`, \
             `poll_input` and other waits), {} of {}:",
            self.rows.len().min(Self::ROW_LIMIT),
            self.rows.len()
        );

        for row in self.rows.iter().take(Self::ROW_LIMIT) {
            let _ = write!(text, "\n  {row}");
        }

        text
    }

    fn format_microseconds(microseconds: u64) -> String {
        let duration = Duration::from_micros(microseconds);

        if duration >= Duration::from_secs(1) {
            format!("{:.2} s", duration.as_secs_f64())
        } else {
            format!("{:.1} ms", duration.as_secs_f64() * 1000.0)
        }
    }
}
