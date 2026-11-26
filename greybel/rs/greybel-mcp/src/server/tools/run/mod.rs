//! Implements `run` in a simulated Grey Hack world or in-game when enabled, also with breakpoints or for several
//! programs that share one world, and `run_tests` for checking a program's output over several cases.

mod debugger;
mod program_group;
mod test_case;

use std::collections::BTreeMap;

use debugger::DebugRun;
use greybel_project::Place;
use greybel_runtime::protocol::LaunchFailure;
use program_group::ProgramGroup;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use test_case::TestCase;

use crate::server::Server;
use crate::server::program::{Program, TerminalInspection};
use crate::server::request::{
    BreakpointRequest, KeyInput, LaunchFailureText, OptionalText, ProgramSelection, RequestError,
    RequestProject, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error("Provide from 1 to {} cases.", TestRunRequest::CASE_LIMIT)]
    CaseCount,
    #[error("Provide from 2 to {} `programs`.", RunRequest::PROGRAM_LIMIT)]
    ProgramCount,
    #[error("Give either one program (`code`, `path` or `project`) or `programs`.")]
    ProgramsWithSource,
    #[error("`{field}` belongs to each of `programs`; give it there.")]
    ProgramField { field: &'static str },
    #[error("`{field}` takes one program, not `programs`.")]
    SingleProgramField { field: &'static str },
}

into_tool_contents!(RunError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunRequest {
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Instead of one program, 2 to 8 programs started together in one simulated world, such as a server and its
    /// client, so one can find what another writes, such as files or services. Each has its own `params`, input and
    /// start delay; the result lists each program's ending and terminal.
    #[serde(default)]
    pub programs: Vec<GroupProgram>,
    /// Where to stop. With `breakpoints`, `watch` or `max_stops` the run also stops at `debugger` statements and
    /// reports each stop's location, call stack, variables and `watch` values, then continues.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop, such as `count + 1` or `items.len`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Maximum number of stops to report: default 20, range 1–100. Breakpoints are removed after the last.
    pub max_stops: Option<u32>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines. Exhausted input returns empty lines, matching cancelled game input.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input` in simulated runs. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous poll, else the key still down, and polls at most once per 250 ms.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// Simulated-world seed text; identical seeds produce identical worlds. Defaults to the project setting, `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout in seconds before termination, not counting the time stopped; for `programs` from the start
    /// of the first: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Uses Grey Hack single-player instead of simulation when the server permits game access.
    #[serde(default)]
    pub in_game: bool,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// Adds a report of the final terminal: each line's styles (colors, sizes, sprites, positions, layout tags)
    /// and notes on wrapping, text past the window's edges, overlapping glyphs, long lines Grey Hack split and
    /// lines scrolled out of view.
    #[serde(default)]
    pub report: bool,
    /// Adds a PNG image of the terminal window at the end of the run, drawn with Grey Hack's fonts, colors and
    /// text rendering.
    #[serde(default)]
    pub screenshot: bool,
    /// Terminal window width in pixels for `report` and `screenshot`: default 1000, from 100 to 4000.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels for `report` and `screenshot`: default 600, from 100 to 4000. The window
    /// shows the end of the output; a taller one shows more of it.
    pub window_height: Option<u16>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TestRunRequest {
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// The cases, each a run of the program with its own `params` and input: from 1 to 50.
    pub cases: Vec<TestCase>,
    /// Simulated-world seed text for every case; defaults to the project setting, `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout of each case in seconds: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

/// One of the `programs` of `run`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GroupProgram {
    /// Name shown in the results; defaults to its number.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub name: Option<String>,
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input` in simulated runs. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous poll, else the key still down, and polls at most once per 250 ms.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// Seconds to wait after the first program starts before starting this one: default 0.
    pub start_delay_seconds: Option<f64>,
}

impl TestRunRequest {
    const CASE_LIMIT: usize = 50;
}

impl RunRequest {
    const PROGRAM_LIMIT: usize = 8;

    /// Whether the run reports stops at breakpoints and `debugger` statements.
    fn is_debug(&self) -> bool {
        !self.breakpoints.is_empty() || !self.watch.is_empty() || self.max_stops.is_some()
    }

    /// Checks that a run of `programs` gives no field that belongs to each program or to one program.
    fn verify_programs(&self) -> Result<(), RunError> {
        if !(2..=Self::PROGRAM_LIMIT).contains(&self.programs.len()) {
            return Err(RunError::ProgramCount);
        }

        if !self.source.is_empty() {
            return Err(RunError::ProgramsWithSource);
        }

        let program_fields = [
            ("params", self.params.is_some()),
            ("input", !self.input.is_empty()),
            ("keys", !self.keys.is_empty()),
        ];
        let single_fields = [
            ("in_game", self.in_game),
            ("breakpoints", !self.breakpoints.is_empty()),
            ("watch", !self.watch.is_empty()),
            ("max_stops", self.max_stops.is_some()),
            ("report", self.report),
            ("screenshot", self.screenshot),
        ];

        if let Some((field, _)) = program_fields.into_iter().find(|(_, is_given)| *is_given) {
            return Err(RunError::ProgramField { field });
        }

        if let Some((field, _)) = single_fields.into_iter().find(|(_, is_given)| *is_given) {
            return Err(RunError::SingleProgramField { field });
        }

        Ok(())
    }
}

#[tool_router(router = run_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Runs GreyScript code or a file in a simulated Grey Hack world, or the game with `in_game`. Uses preset `params`, preset input, and the project's `greybel.json` settings. Returns the final terminal text and exit status, and notes on rich-text tags Grey Hack shows as text. `breakpoints` and `watch` report each stop's variables; `programs` runs several programs in one world; `report` adds each line's styles and layout notes; `screenshot` adds a PNG of the terminal window. `get_shell(\"root\", \"test\")` is the local root shell."
    )]
    async fn run(
        &self,
        Parameters(params): Parameters<RunRequest>,
    ) -> Result<CallToolResult, RunError> {
        if !params.programs.is_empty() {
            params.verify_programs()?;

            return Ok(CallToolResult::success(vec![ContentBlock::text(
                self.run_group(params).await?,
            )]));
        }

        let is_debug = params.is_debug();
        let source = params.source.source()?.documents();
        let entry = source.0.clone();
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;
        let place = self.place(params.in_game)?;

        project.set_run(params.seed, params.params);

        let timeout = Program::timeout_of(params.timeout_seconds);
        let program = Program::new(
            &project,
            source,
            place,
            params.variables,
            params.input,
            is_debug,
        )
        .with_keys(KeyInput::key_presses(&params.keys)?);
        let split_rule = program.split_rule;
        let (width, height) =
            TerminalInspection::window_size(params.window_width, params.window_height);
        let inspection = TerminalInspection {
            report: params.report,
            screenshot: params.screenshot,
            width,
            height,
        };
        let (stops, outcome) = if is_debug {
            let breakpoints = BreakpointRequest::by_file(params.breakpoints, &entry)?;
            let (stops, outcome) = DebugRun::new(breakpoints, params.watch, params.max_stops)
                .run(&program, &self.runtime, timeout)
                .await
                .map_err(|failure| RunError::Launch { failure })?;

            (format!("{stops}\n\n"), outcome)
        } else {
            (String::new(), program.run(&self.runtime, timeout).await)
        };
        let summary = outcome
            .summary(timeout)
            .map_err(|failure| RunError::Launch {
                failure: failure.clone(),
            })?;
        let (sections, image) =
            inspection.contents(&outcome.rich_lines, split_rule, outcome.excess_units);
        let mut contents = vec![ContentBlock::text(format!(
            "{stops}{summary}\n\nTerminal:\n{}{sections}",
            outcome.screen
        ))];

        contents.extend(image);

        Ok(CallToolResult::success(contents))
    }

    #[tool(
        description = "Tests a GreyScript program in the simulated world: runs it once per case with the case's `params` and input, and checks the terminal text at exit against `expected_output`, `contains` and `excludes` and how the program ended. Returns which cases passed and, for each failing case, why and its terminal text."
    )]
    async fn run_tests(
        &self,
        Parameters(params): Parameters<TestRunRequest>,
    ) -> Result<String, RunError> {
        if params.cases.is_empty() || params.cases.len() > TestRunRequest::CASE_LIMIT {
            return Err(RunError::CaseCount);
        }

        let source = params.source.source()?.documents();
        let mut project = RequestProject::open(&source.0, params.profile.as_deref())?;

        project.set_run(params.seed, None);

        let timeout = Program::timeout_of(params.timeout_seconds);
        let mut results = Vec::new();

        for (index, case) in params.cases.iter().enumerate() {
            let mut case_project = project.clone();

            case_project.set_run(None, case.params.clone());

            let program = Program::new(
                &case_project,
                source.clone(),
                Place::Simulation,
                params.variables.clone(),
                case.input.clone(),
                false,
            )
            .with_keys(KeyInput::key_presses(&case.keys)?);
            let outcome = program.run(&self.runtime, timeout).await;

            results.push(case.check(index, &outcome, timeout));
        }

        Ok(TestCase::summary(&results))
    }
}

impl Server {
    /// Runs the `programs` of `params` in one simulated world.
    async fn run_group(&self, params: RunRequest) -> Result<String, RunError> {
        let mut group = ProgramGroup::default();

        for program in params.programs {
            let source = program.source.source()?.documents();
            let mut project = RequestProject::open(&source.0, params.profile.as_deref())?;

            project.set_run(params.seed.clone(), program.params);
            group.add(
                program.name,
                Program::new(
                    &project,
                    source,
                    Place::Simulation,
                    params.variables.clone(),
                    program.input,
                    false,
                )
                .with_keys(KeyInput::key_presses(&program.keys)?),
                program.start_delay_seconds,
            );
        }

        let timeout = Program::timeout_of(params.timeout_seconds);

        group
            .run(&self.runtime, timeout)
            .await
            .map_err(|failure| RunError::Launch { failure })
    }
}
