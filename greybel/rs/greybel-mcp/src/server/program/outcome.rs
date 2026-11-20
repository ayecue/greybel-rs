use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::{Exit, LaunchFailure};

use crate::server::request::{HookVersionWarning, Location};

/// Program exit outcome and captured terminal state.
pub struct Outcome {
    /// Terminal plain text at program exit.
    pub screen: String,
    /// Terminal lines at program exit as printed, with their rich-text tags.
    pub rich_lines: Vec<String>,
    /// UTF-16 units of output Grey Hack's output limit discarded.
    pub excess_units: usize,
    pub exit: Result<Exit, LaunchFailure>,
    /// Indicates termination caused by timeout.
    pub is_timeout: bool,
    /// Warning when Grey Hack's message hook version differs from this build's target version.
    pub hook_version_warning: Option<HookVersionWarning>,
}

impl Outcome {
    /// The outcome of a launch that `failure` prevented.
    pub const fn of_launch_failure(failure: LaunchFailure) -> Self {
        Self {
            screen: String::new(),
            rich_lines: Vec::new(),
            excess_units: 0,
            exit: Err(failure),
            is_timeout: false,
            hook_version_warning: None,
        }
    }

    /// How the program ended, such as `The program completed.`, followed by the crash's stack and the hook version
    /// warning; the launch failure when it didn't start.
    pub fn summary(&self, timeout: Duration) -> Result<String, &LaunchFailure> {
        let mut text = match &self.exit {
            Ok(Exit::Completion) => "The program completed.".to_owned(),
            Ok(Exit::Termination) if self.is_timeout => format!(
                "The program was terminated after {} seconds.",
                timeout.as_secs_f64()
            ),
            Ok(Exit::Termination) => "The program was terminated.".to_owned(),
            Ok(Exit::Crash { message, stack }) => {
                let mut text = format!("The program failed: {message}");

                for location in stack {
                    let _ = write!(
                        text,
                        "\n  at {}",
                        Location {
                            uri: &location.uri,
                            line: location.line,
                            character: location.character,
                        }
                    );
                }

                text
            }
            Err(failure) => return Err(failure),
        };

        if let Some(warning) = &self.hook_version_warning {
            let _ = write!(text, "\n{warning}");
        }

        Ok(text)
    }
}
