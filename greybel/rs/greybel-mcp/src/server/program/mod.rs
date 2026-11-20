//! Programs the tools run: their runtime host, captured terminal, debugger stops and outcome.

mod host;
mod outcome;
mod run;
mod screen;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use greybel_documents::Uri;
use greybel_io::Key;
use greybel_project::Place;
use greybel_runtime::protocol::{Environment, Launch, LaunchFailure};
use greybel_runtime::{LaunchWorld, Runtime};
use greybel_runtime_world::WorldSource;
use greyhack_terminal_text::{LineLimits, LineSplitRule};
pub use host::ProgramHost;
pub use outcome::Outcome;
pub use run::{ProgramEvent, ProgramRun};
use scheduler::TokioScheduler;
use screen::ScreenCapture;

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
            split_rule: Self::split_rule_of(project.manifest.run.line_limits.as_ref()),
        }
    }

    #[must_use]
    pub fn with_keys(mut self, keys: Vec<KeyPress>) -> Self {
        self.keys = keys;

        self
    }

    /// The seed of a simulated launch, `None` for an in-game one.
    pub fn seed(&self) -> Option<&str> {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => Some(seed),
            Environment::Game { .. } => None,
        }
    }

    /// The world a simulated launch runs in, from `source`; `None` for an in-game launch.
    pub async fn world(&self, source: &WorldSource) -> Result<Option<LaunchWorld>, LaunchFailure> {
        let Some(seed) = self.seed() else {
            return Ok(None);
        };

        source
            .launch_world(seed, Rc::new(TokioScheduler::new()), |failure| {
                eprintln!("the run uses a world of its own: {failure}");
            })
            .await
            .map(Some)
    }

    /// Launches the program in `world` on the current `LocalSet`.
    pub fn start(self, world: Option<LaunchWorld>) -> ProgramRun {
        let screen = Rc::new(RefCell::new(ScreenCapture::new(self.split_rule)));
        let hook_version_warning = Rc::new(RefCell::new(None));
        let input = Rc::new(RefCell::new(self.input.into()));
        let keys = Rc::new(RefCell::new(self.keys.into()));
        let (stops, stop_receiver) = tokio::sync::mpsc::unbounded_channel();
        let host = ProgramHost {
            memory: Arc::new(self.memory),
            screen: Rc::clone(&screen),
            input: Rc::clone(&input),
            keys,
            world: RefCell::new(world),
            hook_version_warning: Rc::clone(&hook_version_warning),
            stops,
        };
        let (runtime, controller) = Runtime::with_host(host);

        tokio::task::spawn_local(runtime.serve());

        let exit = Box::pin(controller.launch(self.launch));

        ProgramRun {
            controller,
            exit,
            stops: stop_receiver,
            screen,
            input,
            hook_version_warning,
        }
    }

    /// Runs in a world of `source` until exit or `timeout`, resuming at debugger stops. The world generates before
    /// the timeout starts, so the timeout bounds only program execution.
    pub async fn run(self, source: &WorldSource, timeout: Duration) -> Outcome {
        match self.world(source).await {
            Ok(world) => {
                self.start(world)
                    .finish(tokio::time::Instant::now() + timeout)
                    .await
            }
            Err(failure) => Outcome::of_launch_failure(failure),
        }
    }
}
