mod environment;
mod frame_sheet;
mod function_profile;
mod image_file;
mod input;
mod inspection;
mod notices;
mod outcome;
mod report;
mod run;
mod screen;
mod stop_report;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub use environment::RuntimeEnvironment;
pub use frame_sheet::{FrameSheet, FrameSheetConfig};
pub use function_profile::FunctionProfileTable;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{Io, Key};
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Environment, GameCapture, Launch, LaunchFailure};
use greybel_runtime_client::{RuntimeClient, RuntimeWorld};
use greyhack_terminal_text::{LineLimits, LineSplitRule};
use image_file::PngFile;
pub use input::{InputKind, InputReply, InputRequest, ProgramInput};
pub use inspection::{ImageComparisonRequest, TerminalInspection};
use notices::NoticeContainer;
pub use outcome::Outcome;
use report::ProgramReport;
pub use run::{ProgramEvent, ProgramRun, ProgramRuntime};
pub use screen::{ScreenCapture, ScreenPosition};
use screen::{ScreenStdin, ScreenStdout};
pub use stop_report::{StopReport, WatchOptions};

use crate::server::request::RequestProject;

#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    pub time: Duration,
    pub duration: Duration,
    pub key: Key,
}

pub struct Program {
    pub launch: Launch<'static>,
    pub memory: BTreeMap<Uri, String>,
    pub input: Vec<String>,
    pub keys: Vec<KeyPress>,
    pub split_rule: LineSplitRule,
    pub is_interactive: bool,
    pub has_frame_log: bool,
}

impl Program {
    pub const MAX_TIMEOUT: Duration = Duration::from_secs(120);
    pub const TIMEOUT: Duration = Duration::from_secs(10);

    pub fn create_split_rule(limits: Option<&greybel_project::LineLimits>) -> LineSplitRule {
        limits.map_or(LineSplitRule::Game, |limits| {
            LineSplitRule::Limits(LineLimits::new(
                limits.text_per_line as usize,
                limits.tags_per_line.map(|limit| limit as usize),
            ))
        })
    }

    pub fn resolve_timeout(seconds: Option<f64>) -> Duration {
        seconds
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map_or(Self::TIMEOUT, Duration::from_secs_f64)
            .min(Self::MAX_TIMEOUT)
    }

    pub fn new(
        project: &RequestProject,
        (entry, memory): (Uri, BTreeMap<Uri, String>),
        place: LaunchTarget,
        variables: BTreeMap<String, String>,
        input: Vec<String>,
        debug: bool,
    ) -> Self {
        let mut project = project.clone();

        project.run_variables.extend(variables);

        Self {
            launch: project.launch(&entry, place, debug),
            memory,
            input,
            keys: Vec::new(),
            is_interactive: false,
            has_frame_log: false,
            split_rule: Self::create_split_rule(project.manifest.run.line_limits.as_ref()),
        }
    }

    #[must_use]
    pub fn with_keys(mut self, keys: Vec<KeyPress>) -> Self {
        self.keys = keys;

        self
    }

    #[must_use]
    pub const fn with_function_profile(mut self) -> Self {
        self.launch.profile = Some(true);

        self
    }

    #[must_use]
    pub const fn with_pause_control(mut self) -> Self {
        self.launch.pausable = Some(true);

        self
    }

    #[must_use]
    pub fn with_game_capture(mut self, width: u32, height: u32, frames: bool) -> Self {
        if matches!(self.launch.environment, Environment::Game { .. }) {
            self.launch.game_capture = Some(GameCapture {
                width,
                height,
                frames,
            });
        }

        self
    }

    #[must_use]
    pub const fn with_frame_log(mut self) -> Self {
        self.has_frame_log = true;

        self
    }

    #[must_use]
    pub const fn with_interactive_input(mut self) -> Self {
        self.is_interactive = true;

        self
    }

    pub fn seed(&self) -> Option<&str> {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => Some(seed),
            Environment::Game { .. } => None,
        }
    }

    pub fn format_world(&self, environment: &RuntimeEnvironment) -> String {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => match &environment.world {
                RuntimeWorld::Service(_) => format!("World: seed {seed:?} (shared)."),
                RuntimeWorld::Private(_) => format!("World: seed {seed:?} (private)."),
                RuntimeWorld::Address(address) => {
                    format!("World: seed {seed:?} (server {address}).")
                }
            },
            Environment::Game { .. } => "World: Grey Hack single-player.".to_owned(),
        }
    }

    pub async fn start_runtime(
        &self,
        source: &RuntimeEnvironment,
    ) -> Result<ProgramRuntime, LaunchFailure> {
        let mut capture = ScreenCapture::new(self.split_rule);

        if self.has_frame_log {
            capture = capture.with_frame_log();
        }

        let screen = Rc::new(RefCell::new(capture));
        let notices = Rc::new(RefCell::new(NoticeContainer::default()));
        let (requests, input_requests) = if self.is_interactive {
            let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();

            (Some(requests), Some(receiver))
        } else {
            (None, None)
        };
        let input = Rc::new(ProgramInput::new(
            self.input.clone(),
            self.keys.clone(),
            requests,
        ));
        let (stops, stop_receiver) = tokio::sync::mpsc::unbounded_channel();
        let io = Io {
            stdout: Rc::new(ScreenStdout {
                screen: Rc::clone(&screen),
            }),
            stdin: Rc::new(ScreenStdin {
                screen: Rc::clone(&screen),
                input: Rc::clone(&input),
                down_key: RefCell::new(None),
            }),
        };
        let runtime = RuntimeClient::start(
            &source.launcher,
            &source.world,
            self.seed(),
            io,
            self.create_documents(),
            Rc::new(ProgramReport {
                input: Rc::clone(&input),
                screen: Rc::clone(&screen),
                stops,
                notices: Rc::clone(&notices),
            }),
        )
        .await
        .map_err(|error| LaunchFailure::Unreachable {
            message: error.to_string(),
        })?;

        Ok(ProgramRuntime {
            runtime,
            stops: stop_receiver,
            screen,
            input,
            input_requests,
            notices,
        })
    }

    pub async fn start(self, source: &RuntimeEnvironment) -> Result<ProgramRun, LaunchFailure> {
        let runtime = self.start_runtime(source).await?;

        Ok(runtime.launch(&self.launch))
    }

    fn create_documents(&self) -> FsProvider {
        let folder = self
            .launch
            .root
            .as_deref()
            .and_then(|root| Uri::parse(root).ok())
            .or_else(|| {
                Uri::parse(&self.launch.entry)
                    .ok()
                    .and_then(|entry| entry.dirname().ok())
            });

        FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders(folder))
            .with_memory(Arc::new(self.memory.clone()))
    }

    /// The runtime and world start before the timeout starts, so the timeout bounds only program execution.
    pub async fn run(self, source: &RuntimeEnvironment, timeout: Duration) -> Outcome {
        match self.start(source).await {
            Ok(run) => run.finish(tokio::time::Instant::now() + timeout).await,
            Err(failure) => Outcome::from_launch_failure(failure),
        }
    }
}
