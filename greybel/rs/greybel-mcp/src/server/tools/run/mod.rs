//! Implements `run` in a simulated Grey Hack world or in-game when enabled, `run_tests` for checking a program's
//! output over several cases, and `run_programs` for programs that share one world.

mod inspection;
mod program_group;
mod test_case;

use std::collections::BTreeMap;

use greybel_project::Place;
use greybel_runtime::protocol::LaunchFailure;
use inspection::TerminalInspection;
use program_group::ProgramGroup;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use test_case::TestCase;

use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{
    KeyInput, LaunchFailureText, RequestError, RequestProject, Source, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error(
        "This server doesn't run programs in the game; that needs a server started with `greybel mcp --allow-game`."
    )]
    GameAccess,
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error("Provide from 1 to {} cases.", TestRunRequest::CASE_LIMIT)]
    CaseCount,
    #[error(
        "Provide from 2 to {} programs.",
        ProgramGroupRunRequest::PROGRAM_LIMIT
    )]
    ProgramCount,
}

into_tool_contents!(RunError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunRequest {
    /// GreyScript source to run, with imports resolved from the current folder.
    pub code: Option<String>,
    /// Path of the GreyScript file to run.
    pub path: Option<String>,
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
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout in seconds before termination: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Uses Grey Hack single-player instead of simulation when the server permits game access.
    #[serde(default)]
    pub in_game: bool,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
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
    /// GreyScript source to test, with imports resolved from the current folder.
    pub code: Option<String>,
    /// Path of the GreyScript file to test.
    pub path: Option<String>,
    /// The cases, each a run of the program with its own `params` and input: from 1 to 50.
    pub cases: Vec<TestCase>,
    /// Simulated-world seed text for every case; defaults to the project setting, `test`.
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout of each case in seconds: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProgramGroupRunRequest {
    /// The programs, from 2 to 8, started together in one simulated world, so one can find what another writes,
    /// such as files or services.
    pub programs: Vec<GroupProgram>,
    /// Simulated-world seed text; defaults to the project setting, `test`.
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Timeout in seconds, from the start of the first program, before every program still running is
    /// terminated: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

/// One program of `run_programs`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GroupProgram {
    /// Name shown in the results; defaults to its number.
    pub name: Option<String>,
    /// GreyScript source to run, with imports resolved from the current folder.
    pub code: Option<String>,
    /// Path of the GreyScript file to run.
    pub path: Option<String>,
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

impl ProgramGroupRunRequest {
    const PROGRAM_LIMIT: usize = 8;
}

#[tool_router(router = run_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Runs GreyScript code or a file in a simulated Grey Hack world. Uses preset `params`, preset input, and the project's `greybel.json` settings. Returns the final terminal text and exit status, and notes on rich-text tags Grey Hack shows as text. `report` adds each line's styles and layout notes; `screenshot` adds a PNG of the terminal window. `get_shell(\"root\", \"test\")` is the local root shell."
    )]
    async fn run(
        &self,
        Parameters(params): Parameters<RunRequest>,
    ) -> Result<CallToolResult, RunError> {
        let source = Source::of(params.code, params.path)?.documents();
        let mut project = RequestProject::open(&source.0, params.profile.as_deref())?;
        let place = if params.in_game {
            if !self.options.allow_game {
                return Err(RunError::GameAccess);
            }

            Place::Game {
                port: self.options.port,
            }
        } else {
            Place::Simulation
        };

        project.set_run(params.seed, params.params);

        let timeout = Program::timeout_of(params.timeout_seconds);
        let program = Program::new(
            &project,
            source,
            place,
            params.variables,
            params.input,
            false,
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
        let outcome = program.run(&self.options.world, timeout).await;
        let summary = outcome
            .summary(timeout)
            .map_err(|failure| RunError::Launch {
                failure: failure.clone(),
            })?;
        let (sections, image) =
            inspection.contents(&outcome.rich_lines, split_rule, outcome.excess_units);
        let mut contents = vec![ContentBlock::text(format!(
            "{summary}\n\nTerminal:\n{}{sections}",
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

        let source = Source::of(params.code, params.path)?.documents();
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
            let outcome = program.run(&self.options.world, timeout).await;

            results.push(case.check(index, &outcome, timeout));
        }

        Ok(TestCase::summary(&results))
    }

    #[tool(
        description = "Runs from 2 to 8 GreyScript programs at once in one simulated Grey Hack world, such as a server and its client, each with its own `params`, input and start delay. Returns each program's exit status and final terminal text."
    )]
    async fn run_programs(
        &self,
        Parameters(params): Parameters<ProgramGroupRunRequest>,
    ) -> Result<String, RunError> {
        if params.programs.len() < 2
            || params.programs.len() > ProgramGroupRunRequest::PROGRAM_LIMIT
        {
            return Err(RunError::ProgramCount);
        }

        let mut group = ProgramGroup::default();

        for program in params.programs {
            let source = Source::of(program.code, program.path)?.documents();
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
            .run(&self.options.world, timeout)
            .await
            .map_err(|failure| RunError::Launch { failure })
    }
}
