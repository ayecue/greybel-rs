//! Programs the tools run: their runtime host, captured terminal, debugger stops and outcome.

mod environment;
mod input;
mod inspection;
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
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{Io, Key};
use greybel_project::Place;
use greybel_runtime::protocol::{Environment, Launch, LaunchFailure};
use greybel_runtime_client::RuntimeClient;
use greyhack_terminal_text::{LineLimits, LineSplitRule};
pub use input::{InputKind, InputReply, InputRequest, ProgramInput};
pub use inspection::TerminalInspection;
pub use outcome::Outcome;
use report::ProgramReport;
pub use run::{ProgramEvent, ProgramRun, ProgramRuntime};
pub use screen::{ScreenCapture, ScreenPosition};
use screen::{ScreenStdin, ScreenStdout};
pub use stop_report::StopReport;

use crate::server::request::RequestProject;

/// A key pressed at `at` after the program starts that stays down for `duration`.
#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    pub at: Duration,
    pub duration: Duration,
    pub key: Key,
}

/// Program launch and its supplied input.
pub struct Program {
    pub launch: Launch<'static>,
    /// In-memory filesystem overrides, including directly supplied source.
    pub memory: BTreeMap<Uri, String>,
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input`, in order.
    pub keys: Vec<KeyPress>,
    /// How the captured output splits long lines.
    pub split_rule: LineSplitRule,
    /// Reads past the preset input wait for a response to the request [`ProgramRun::next_event`] returns instead of
    /// ending.
    pub is_interactive: bool,
}

impl Program {
    pub const MAX_TIMEOUT: Duration = Duration::from_secs(120);
    pub const TIMEOUT: Duration = Duration::from_secs(10);

    /// The line-split rule from `greybel.json`'s `run.lineLimits`.
    pub fn split_rule_of(limits: Option<&greybel_project::LineLimits>) -> LineSplitRule {
        limits.map_or(LineSplitRule::Game, |limits| {
            LineSplitRule::Limits(LineLimits::new(
                limits.text_per_line as usize,
                limits.tags_per_line.map(|limit| limit as usize),
            ))
        })
    }

    /// The timeout of a request's `timeout_seconds`: [`Self::TIMEOUT`] by default, at most [`Self::MAX_TIMEOUT`].
    pub fn timeout_of(seconds: Option<f64>) -> Duration {
        seconds
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map_or(Self::TIMEOUT, Duration::from_secs_f64)
            .min(Self::MAX_TIMEOUT)
    }

    /// The launch of `entry` in `project` at `place`, with `variables` over the project's `#envar` values, the
    /// program reading `input` and debugging enabled when `debug` is set.
    pub fn new(
        project: &RequestProject,
        (entry, memory): (Uri, BTreeMap<Uri, String>),
        place: Place,
        variables: BTreeMap<String, String>,
        input: Vec<String>,
        debug: bool,
    ) -> Self {
        let mut all_variables = project.run_variables();

        all_variables.extend(variables);

        Self {
            launch: project.launch(&entry, place, all_variables, debug),
            memory,
            input,
            keys: Vec::new(),
            is_interactive: false,
            split_rule: Self::split_rule_of(project.manifest.run.line_limits.as_ref()),
        }
    }

    #[must_use]
    pub fn with_keys(mut self, keys: Vec<KeyPress>) -> Self {
        self.keys = keys;

        self
    }

    /// Makes reads past the preset input wait for a response instead of ending as cancelled input.
    #[must_use]
    pub const fn with_interactive_input(mut self) -> Self {
        self.is_interactive = true;

        self
    }

    /// The seed of a simulated launch, `None` for an in-game one.
    pub fn seed(&self) -> Option<&str> {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => Some(seed),
            Environment::Game { .. } => None,
        }
    }

    /// Requests the program's runtime from `source`: the machine's daemon starts it with the world server of the
    /// launch's seed. It reads the program's files, the in-memory ones first, and shows its terminal on a
    /// [`ScreenCapture`].
    ///
    /// # Errors
    ///
    /// Returns [`LaunchFailure::Unreachable`] when the runtime couldn't start.
    pub async fn start_runtime(
        &self,
        source: &RuntimeEnvironment,
    ) -> Result<ProgramRuntime, LaunchFailure> {
        let screen = Rc::new(RefCell::new(ScreenCapture::new(self.split_rule)));
        let hook_version_warning = Rc::new(RefCell::new(None));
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
            self.documents(),
            Rc::new(ProgramReport {
                input: Rc::clone(&input),
                stops,
                hook_version_warning: Rc::clone(&hook_version_warning),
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
            hook_version_warning,
        })
    }

    /// Starts the program's runtime from `source` and launches the program.
    ///
    /// # Errors
    ///
    /// Returns [`LaunchFailure::Unreachable`] when the runtime couldn't start.
    pub async fn start(self, source: &RuntimeEnvironment) -> Result<ProgramRun, LaunchFailure> {
        let runtime = self.start_runtime(source).await?;

        Ok(runtime.launch(&self.launch))
    }

    /// The program's files: the in-memory ones, else on disk, with the project folder the runtime finds files in.
    fn documents(&self) -> FsProvider {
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

    /// Runs in the world of its seed until exit or `timeout`, resuming at debugger stops. The runtime and the world
    /// start before the timeout starts, so the timeout bounds only program execution.
    pub async fn run(self, source: &RuntimeEnvironment, timeout: Duration) -> Outcome {
        match self.start(source).await {
            Ok(run) => run.finish(tokio::time::Instant::now() + timeout).await,
            Err(failure) => Outcome::of_launch_failure(failure),
        }
    }
}
