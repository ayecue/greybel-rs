use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::ProfileReport;

use crate::server::request::Location;

struct FunctionProfileRow {
    text: String,
    last_call: Duration,
}

pub struct FunctionProfileTable {
    rows: Vec<FunctionProfileRow>,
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

                FunctionProfileRow {
                    text: format!(
                        "{}{place}: {} calls, self {}, total {}, waiting {}",
                        function.name,
                        function.calls,
                        Self::format_microseconds(function.self_microseconds),
                        Self::format_microseconds(function.total_microseconds),
                        Self::format_microseconds(function.wait_microseconds)
                    ),
                    last_call: Duration::from_micros(function.last_call_microseconds),
                }
            })
            .collect();

        Self { rows }
    }

    pub fn format(
        &self,
        limit: Option<u32>,
        is_per_frame: bool,
        first_frame: Option<Duration>,
    ) -> String {
        let rows: Vec<&FunctionProfileRow> = self
            .rows
            .iter()
            .filter(|row| !is_per_frame || first_frame.is_some_and(|frame| row.last_call > frame))
            .collect();
        let limit = limit.map_or(Self::ROW_LIMIT, |limit| {
            if limit == 0 {
                usize::MAX
            } else {
                limit as usize
            }
        });
        let mut text = format!(
            "Functions by self time (total includes called functions; waiting is time in `wait`, `user_input`, \
             `poll_input` and other waits), {} of {}:",
            rows.len().min(limit),
            rows.len()
        );

        if is_per_frame {
            text.push_str("\nOnly functions called after the first frame are shown.");
        }

        for row in rows.into_iter().take(limit) {
            let _ = write!(text, "\n  {}", row.text);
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
