use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::{Exit, LaunchFailure};
use greyhack_terminal_video::{FrameLog, RegionLayout};

use super::command_log::CommandLog;
use super::{ExtensionUse, FunctionProfileTable, LayoutTimeList, LineProfileTable};
use crate::server::request::{HookVersionWarning, Location};

pub struct Outcome {
    pub screen: String,
    pub rich_lines: Vec<String>,
    pub region_layout: RegionLayout,
    pub excess_units: usize,
    pub extension_use: ExtensionUse,
    pub exit: Result<Exit, LaunchFailure>,
    pub is_timeout: bool,
    pub hook_version_warning: Option<HookVersionWarning>,
    pub messages: Vec<String>,
    /// Notes on `build.pack` modules that no earlier run of this server noted with the same content.
    pub pack_notes: Vec<String>,
    pub frames: Option<FrameLog>,
    pub game_image: Option<Box<Result<Vec<u8>, String>>>,
    pub function_profile: Option<FunctionProfileTable>,
    pub line_profile: Option<LineProfileTable>,
    pub layout_times: LayoutTimeList,
    pub key_deliveries: Option<String>,
}

impl Outcome {
    pub const fn from_launch_failure(failure: LaunchFailure) -> Self {
        Self {
            screen: String::new(),
            rich_lines: Vec::new(),
            region_layout: RegionLayout::new(),
            excess_units: 0,
            extension_use: ExtensionUse {
                has_command_lines: false,
                memory_bytes: 0,
                overfull_update_count: 0,
                command_log: CommandLog::new(),
            },
            exit: Err(failure),
            is_timeout: false,
            hook_version_warning: None,
            messages: Vec::new(),
            pack_notes: Vec::new(),
            frames: None,
            game_image: None,
            function_profile: None,
            line_profile: None,
            layout_times: LayoutTimeList::new(),
            key_deliveries: None,
        }
    }

    pub fn format_summary(&self, timeout: Duration) -> Result<String, &LaunchFailure> {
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

        for message in self.pack_notes.iter().chain(&self.messages) {
            let _ = write!(text, "\n{message}");
        }

        Ok(text)
    }
}
