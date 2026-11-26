//! Command reporting: progress on stdout unless silenced, and failures on stderr.

use std::cell::Cell;
use std::fmt::Display;
use std::io::{IsTerminal as _, Write as _};

use clap::Args;
use greybel_builder::protocol::{BuildFailure, DeployProgress, DeployStage, HookVersionNotice};
use greybel_builder_client::DeployReport;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{Exit, LaunchFailure};

/// Progress reporting enabled.
#[derive(Debug, Clone, Copy, Args)]
pub struct Report {
    /// Suppress progress output and report failures only.
    #[arg(long)]
    silent: bool,
}

impl Report {
    /// Write `message` to stdout when progress reporting is enabled.
    pub fn progress(self, message: impl Display) {
        if !self.silent {
            println!("{message}");
        }
    }
}

/// Progress of a deployment into Grey Hack on stdout unless silenced. A terminal shows one line that each report
/// rewrites, cleared when this is dropped; other output gets a line per stage.
pub struct DeployLog {
    report: Report,
    is_terminal: bool,
    stage: Cell<Option<DeployStage>>,
}

impl DeployLog {
    pub fn new(report: Report) -> Self {
        Self {
            report,
            is_terminal: std::io::stdout().is_terminal(),
            stage: Cell::new(None),
        }
    }
}

impl DeployReport for DeployLog {
    fn hook_version(&self, notice: &HookVersionNotice<'_>) {
        if self.is_terminal && self.stage.get().is_some() {
            print!("\r\x1b[2K");
        }

        HookVersionWarning {
            version: &notice.version,
            target_version: &notice.target_version,
        }
        .report();
    }

    fn progress(&self, progress: &DeployProgress<'_>) {
        if self.report.silent {
            return;
        }

        let is_new_stage = self.stage.replace(Some(progress.stage)) != Some(progress.stage);

        if self.is_terminal {
            print!("\r\x1b[2K{progress}");

            let _ = std::io::stdout().flush();
        } else if is_new_stage {
            println!("{progress}");
        }
    }
}

impl Drop for DeployLog {
    fn drop(&mut self) {
        if self.is_terminal && self.stage.get().is_some() {
            print!("\r\x1b[2K");

            let _ = std::io::stdout().flush();
        }
    }
}

/// Warning that Grey Hack's message hook version differs from this build's target version.
pub struct HookVersionWarning<'a> {
    pub version: &'a str,
    pub target_version: &'a str,
}

impl HookVersionWarning<'_> {
    pub fn report(&self) {
        eprintln!(
            "Warning: Grey Hack's message hook is version {}, and this Greybel uses {}. Run `greybel setup hook install` to update it.",
            self.version, self.target_version
        );
    }
}

/// Command failure, printed to stderr as `label: message`.
#[derive(Debug)]
pub struct Failure {
    label: &'static str,
    message: String,
}

impl Failure {
    pub fn new(label: &'static str, message: impl Display) -> Self {
        Self {
            label,
            message: message.to_string(),
        }
    }

    /// Command given what it can't work with.
    pub fn input(message: impl Display) -> Self {
        Self::new("Invalid input", message)
    }

    /// Failed build, import or transformation, at its location if it has one.
    pub fn build(failure: &BuildFailure) -> Self {
        let location = match failure {
            BuildFailure::Invalid {
                location: Some(location),
                ..
            } => Some(SourcePlace::new(
                &location.uri,
                location.line,
                location.character,
            )),
            _ => None,
        };

        Self::new("Build error", Self::format_with_place(failure, location))
    }

    /// Program that couldn't start, at its location if it has one.
    pub fn launch(failure: &LaunchFailure) -> Self {
        let (label, location) = match failure {
            LaunchFailure::Invalid { location, .. } => (
                "Prepare error",
                location.as_ref().map(|location| {
                    SourcePlace::new(&location.uri, location.line, location.character)
                }),
            ),
            LaunchFailure::Unreachable { .. } | LaunchFailure::Unavailable => {
                ("Grey Hack error", None)
            }
            LaunchFailure::Busy => ("Runtime error", None),
        };

        Self::new(label, Self::format_with_place(failure, location))
    }

    /// `failure`, followed by ` at ` and the place when there is one.
    fn format_with_place(failure: impl Display, place: Option<SourcePlace<'_>>) -> String {
        match place {
            Some(place) => format!("{failure} at {place}"),
            None => failure.to_string(),
        }
    }

    /// Write the failure to stderr.
    pub fn report(&self) {
        eprintln!("{}: {}", self.label, self.message);
    }

    /// How a program run ended, as the result of the command that ran it: `Ok` for a completed program; otherwise,
    /// the crash, termination, or startup failure.
    pub fn of_exit(exit: Result<Exit, LaunchFailure>) -> Result<(), Self> {
        match exit {
            Ok(Exit::Completion) => Ok(()),
            Ok(Exit::Crash { message, stack }) => {
                let mut text = message;

                for location in stack {
                    text.push_str("\n  at ");
                    text.push_str(
                        &SourcePlace::new(&location.uri, location.line, location.character)
                            .to_string(),
                    );
                }

                Err(Self::new("Runtime error", text))
            }
            Ok(Exit::Termination) => Err(Self::new(
                "Terminated",
                "The program was ended before its end.",
            )),
            Err(failure) => Err(Self::launch(&failure)),
        }
    }
}

/// A source location, shown as `path:line:character` with the path `FsProvider::display_path` shows.
pub struct SourcePlace<'a> {
    uri: &'a str,
    line: u32,
    character: u32,
}

impl<'a> SourcePlace<'a> {
    pub const fn new(uri: &'a str, line: u32, character: u32) -> Self {
        Self {
            uri,
            line,
            character,
        }
    }
}

impl Display for SourcePlace<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let path = Uri::parse(self.uri).map_or_else(
            |_| self.uri.to_owned(),
            |uri| FsProvider::display_path(&uri),
        );

        write!(formatter, "{path}:{}:{}", self.line, self.character)
    }
}
