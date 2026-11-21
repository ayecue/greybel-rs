//! Implements `debug`: runs a program in the simulated world and reports its variables at breakpoints.

use std::collections::BTreeMap;

use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::LaunchFailure;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::program::{Program, ProgramEvent, StopReport};
use crate::server::request::{
    BreakpointRequest, KeyInput, LaunchFailureText, OptionalText, ProgramSelection, RequestError,
    RequestProject, into_tool_contents,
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
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Debugs in Grey Hack single-player instead of the simulated world when the server permits game access.
    #[serde(default)]
    pub in_game: bool,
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
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout in seconds, not counting the time stopped: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

impl DebugRequest {
    const DEFAULT_STOPS: u32 = 20;
    const MAX_STOPS: u32 = 100;
}

#[tool_router(router = debug_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Debugs GreyScript code or a file in the simulated Grey Hack world, or the game with `in_game`: stops at `breakpoints` and `debugger` statements and reports, for each stop, its location, the call stack, the current frame's variables and the values of `watch` expressions, then continues. Returns the stops, the exit status and the final terminal text."
    )]
    async fn debug(
        &self,
        Parameters(params): Parameters<DebugRequest>,
    ) -> Result<String, DebugError> {
        let source = params.source.source()?.documents();
        let entry = source.0.clone();
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;

        project.set_run(params.seed, params.params);

        let breakpoints = BreakpointRequest::by_file(params.breakpoints, &entry)?;

        let timeout = Program::timeout_of(params.timeout_seconds);
        let program = Program::new(
            &project,
            source,
            self.place(params.in_game)?,
            params.variables,
            params.input,
            true,
        )
        .with_keys(KeyInput::key_presses(&params.keys)?);
        let runtime = program
            .start_runtime(&self.runtime)
            .await
            .map_err(|failure| DebugError::Launch { failure })?;
        let mut report = StopReport::new(
            params.watch,
            params
                .max_stops
                .unwrap_or(DebugRequest::DEFAULT_STOPS)
                .clamp(1, DebugRequest::MAX_STOPS),
        );

        for (uri, lines) in &breakpoints {
            let verification = runtime
                .runtime()
                .set_breakpoints(&uri.to_string(), lines)
                .await;

            report.add_breakpoint_rejections(&FsProvider::display_path(uri), &verification);
        }

        let mut program_run = runtime.launch(&program.launch);

        let mut execution_budget = timeout;
        let outcome = loop {
            let wait_start = tokio::time::Instant::now();

            match program_run.next_event(wait_start + execution_budget).await {
                ProgramEvent::Exit(exit) => break program_run.outcome(exit, false),
                ProgramEvent::Stop(notice) => {
                    execution_budget = execution_budget.saturating_sub(wait_start.elapsed());
                    report.add_stop(program_run.runtime(), &notice).await;

                    if report.is_full() {
                        for uri in breakpoints.keys() {
                            program_run
                                .runtime()
                                .set_breakpoints(&uri.to_string(), &[])
                                .await;
                        }
                    }

                    program_run.runtime().resume();
                }
                ProgramEvent::Input(request) => request.cancel(),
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
