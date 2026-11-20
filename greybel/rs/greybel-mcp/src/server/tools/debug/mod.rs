//! Implements `debug`: runs a program in the simulated world and reports its variables at breakpoints.

mod stop_report;

use std::collections::BTreeMap;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Place;
use greybel_runtime::protocol::{LaunchFailure, SourceBreakpoint};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use stop_report::StopReport;

use crate::server::Server;
use crate::server::program::{Program, ProgramEvent};
use crate::server::request::{
    KeyInput, LaunchFailureText, RequestError, RequestProject, Source, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum DebugError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
}

into_tool_contents!(DebugError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DebugRequest {
    /// GreyScript source to debug, with imports resolved from the current folder. Its file is `code.src`.
    pub code: Option<String>,
    /// Path of the GreyScript file to debug.
    pub path: Option<String>,
    /// Where to stop. The program also stops at `debugger` statements.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop, such as `count + 1` or `items.len`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Maximum number of stops to report: default 20, range 1–100. Breakpoints are removed after the last.
    pub max_stops: Option<u32>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input` in simulated runs. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous poll, else the key still down, and polls at most once per 250 ms.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// Simulated-world seed text; defaults to the project setting, `test`.
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout in seconds, not counting the time stopped: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

/// A line to stop at.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct BreakpointRequest {
    /// File of the line; defaults to the debugged file.
    pub path: Option<String>,
    /// One-based line number.
    pub line: u32,
    /// Expression that must be true for the program to stop.
    pub condition: Option<String>,
    /// Which hits stop the program, counting those whose condition is true: `5`, `>= 5`, `== 5`, `> 5`, `< 5`,
    /// `<= 5` or `% 5` (every fifth).
    pub hit_condition: Option<String>,
}

impl DebugRequest {
    const DEFAULT_STOPS: u32 = 20;
    const MAX_STOPS: u32 = 100;
}

#[tool_router(router = debug_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Debugs GreyScript code or a file in the simulated Grey Hack world: stops at `breakpoints` and `debugger` statements and reports, for each stop, its location, the call stack, the current frame's variables and the values of `watch` expressions, then continues. Returns the stops, the exit status and the final terminal text."
    )]
    async fn debug(
        &self,
        Parameters(params): Parameters<DebugRequest>,
    ) -> Result<String, DebugError> {
        let source = Source::of(params.code, params.path)?.documents();
        let entry = source.0.clone();
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;

        project.set_run(params.seed, params.params);

        let mut breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>> = BTreeMap::new();

        for breakpoint in params.breakpoints {
            let uri = match &breakpoint.path {
                Some(path) => Source::file_uri(path)?,
                None => entry.clone(),
            };

            breakpoints.entry(uri).or_default().push(SourceBreakpoint {
                line: breakpoint.line,
                condition: breakpoint.condition,
                hit_condition: breakpoint.hit_condition,
                log_message: None,
            });
        }

        let timeout = Program::timeout_of(params.timeout_seconds);
        let program = Program::new(
            &project,
            source,
            Place::Simulation,
            params.variables,
            params.input,
            true,
        )
        .with_keys(KeyInput::key_presses(&params.keys)?);
        let world = program
            .world(&self.options.world)
            .await
            .map_err(|failure| DebugError::Launch { failure })?;
        let mut program_run = program.start(world);
        let mut report = StopReport::new(
            params.watch,
            params
                .max_stops
                .unwrap_or(DebugRequest::DEFAULT_STOPS)
                .clamp(1, DebugRequest::MAX_STOPS),
        );

        for (uri, lines) in &breakpoints {
            let verification = program_run
                .controller()
                .set_breakpoints(&uri.to_string(), lines);

            report.add_breakpoint_rejections(&FsProvider::display_path(uri), &verification);
        }

        let mut execution_budget = timeout;
        let outcome = loop {
            let wait_start = tokio::time::Instant::now();

            match program_run.next_event(wait_start + execution_budget).await {
                ProgramEvent::Exit(exit) => break program_run.outcome(exit, false),
                ProgramEvent::Stop(notice) => {
                    execution_budget = execution_budget.saturating_sub(wait_start.elapsed());
                    report.add_stop(program_run.controller(), &notice).await;

                    if report.is_full() {
                        for uri in breakpoints.keys() {
                            program_run
                                .controller()
                                .set_breakpoints(&uri.to_string(), &[]);
                        }
                    }

                    program_run.controller().resume();
                }
                ProgramEvent::Deadline => {
                    let exit = program_run.terminate().await;

                    break program_run.outcome(exit, true);
                }
            }
        };
        let summary = outcome
            .summary(timeout)
            .map_err(|failure| DebugError::Launch {
                failure: failure.clone(),
            })?;

        Ok(format!(
            "{}\n\n{summary}\n\nTerminal:\n{}",
            report.text(),
            outcome.screen
        ))
    }
}
