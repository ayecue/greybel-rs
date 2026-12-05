mod debugger;
mod frame_work;
mod game_estimate;
mod program_group;
mod test_case;
mod work_spread;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use debugger::DebugRun;
use frame_work::FrameWorkList;
pub(in crate::server::tools) use game_estimate::GameEstimate;
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, LaunchFailure};
use program_group::ProgramGroup;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use test_case::TestCase;
use work_spread::WorkSpread;

use crate::server::Server;
use crate::server::program::{FrameSheet, FrameWork, Program};
use crate::server::request::{
    BreakpointRequest, Feature, FramesRequest, InspectionRequest, KeyClock, KeyInput,
    LaunchFailureText, OptionalText, ProgramSelection, RequestError, RequestProject,
    SourceDocument, TerminalDetail, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error(
        "Provide from 1 to {} cases, in `cases` and `cases_path` together.",
        TestRunRequest::CASE_LIMIT
    )]
    CaseCount,
    #[error("The cases of {path} can't be read: {message}")]
    CaseFile { path: String, message: String },
    #[error("Provide from 2 to {} `programs`.", RunRequest::PROGRAM_LIMIT)]
    ProgramCount,
    #[error("Give either one program (`code`, `path` or `project`) or `programs`.")]
    ProgramsWithSource,
    #[error("`{field}` belongs to each of `programs`; give it there.")]
    ProgramField { field: &'static str },
    #[error("`{field}` takes one program, not `programs`.")]
    SingleProgramField { field: &'static str },
    #[error(
        "`repeat` takes {} to {} runs of a program without `breakpoints`, `watch` or `max_stops`, and requires \
         `performance`.",
        WorkSpread::MIN_RUN_COUNT,
        WorkSpread::MAX_RUN_COUNT
    )]
    Repeat,
}

into_tool_contents!(RunError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunRequest {
    /// The program: `code`, `path`, or `project` with `entry`. With `code` and `project`, the snippet is a virtual
    /// `code.src` in the first entry's folder, or the folder of `entry`, with project imports, settings and assets.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// 2 to 8 programs started together in one simulated world instead of one program, such as a server and its
    /// client. Each has its own `params`, input and start delay; the result lists each program's exit and terminal.
    /// These options require one program instead: `in_game`, `breakpoints`, `watch`, `max_stops`, `report`,
    /// `screenshot`, `screenshot_path`, `terminal: "none"`, `performance` and `frames`.
    #[serde(default)]
    pub programs: Vec<GroupProgram>,
    /// Where to stop. With `breakpoints`, `watch` or `max_stops` the run also stops at `debugger` statements and
    /// reports each stop's location, call stack, variables and `watch` values, then continues.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop, such as `count + 1` or `items.len`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Lists the local variables at each stop: default true; false shows only the location, calls and `watch`
    /// values.
    pub locals: Option<bool>,
    /// Maximum number of stops to report: default 20, range 1–100. Breakpoints are removed after the last.
    pub max_stops: Option<u32>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Greybel features the run enables; omit for all. Without `terminal-extension` the terminal is vanilla Grey
    /// Hack: `greybel.init` shows its "Press any key to continue" prompt and returns 0, command lines print as text, and
    /// nothing executes them. Use this to
    /// test a program's fallback when the terminal extension is unavailable.
    pub features: Option<Vec<Feature>>,
    /// Ordered program input lines. Exhausted input returns empty lines, matching cancelled game input.
    #[serde(default)]
    pub input: Vec<String>,
    /// With `code` alone, also writes the current project's `build.assets` files and `build.pack` upload files;
    /// without it the run changes nothing in the world's asset folder. `code` with `project` and runs of files always
    /// write them.
    #[serde(default)]
    pub assets: bool,
    /// Key presses for `poll_input` and any-key `user_input`; in-game runs send them to the game as its terminal
    /// does for a player's keys. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous keyboard-reading poll, else the key still down; calls within 250 ms of that poll return an empty string without restarting the interval.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What `keys` times count from: `start` (default), `first_output`, the program's first frame, ignoring
    /// terminal-extension probes and command lines, or `{"output": "text"}`, the first output after which the terminal
    /// shows that text, matched against the visible
    /// text without rich-text tags; the last two suit in-game runs whose start-up time varies.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// Simulated-world seed text; identical seeds produce identical worlds. Defaults to the nearest project's
    /// `run.seed`; a file outside a project uses `test`, and `code` uses the current folder's project or `test`.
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
    /// A report or screenshot of the terminal at the end of the run.
    #[serde(flatten)]
    pub inspection: InspectionRequest,
    /// Adds images of frames, the terminal after each output batch: a contact sheet, or `separate` images.
    pub frames: Option<FramesRequest>,
    /// Adds performance figures: frames in simulated runs or terminal updates in-game, their intervals and output
    /// size, and in simulated and in-game runs the calls, self time, total time and waiting time of each function.
    /// In-game runs also report scene `Show` commands in total and per update, text layout time, and terminal-extension
    /// command decoding and execution time. Profiling makes an in-game run about 30–40% slower (45–50% with
    /// `line_profile`), so measure frame times without it.
    #[serde(default)]
    pub performance: bool,
    /// Number of functions in the performance table, by descending self time: default 15; 0 lists all. Requires
    /// `performance`.
    pub function_limit: Option<u32>,
    /// Counts only the calls and times after the first frame in the performance table, omitting start-up work, and
    /// adds each function's self time per frame and share of the frames' work; an in-game profile lists the functions
    /// called after the first frame with their totals. Requires `performance`.
    #[serde(default)]
    pub per_frame: bool,
    /// Adds a table of source lines by self time: hits, self time, share and the line's text, to find the costly
    /// statements inside a function, in simulated and in-game runs (a message hook with line profiling). Requires
    /// `performance`.
    #[serde(default)]
    pub line_profile: bool,
    /// Number of lines in the line table, by descending self time: default 15; 0 lists all. Requires
    /// `line_profile`.
    pub line_limit: Option<u32>,
    /// Lists each frame's interpreter work: a bar chart and the values in ms by frame number, to find frames that
    /// spike; in the game, each terminal update's work as Grey Hack measured it. Requires `performance`.
    #[serde(default)]
    pub frame_work: bool,
    /// Adds the commands of Greybel's terminal extension the program printed, which the terminal text omits:
    /// the number of command lines and their characters, the commands by kind, and the first 12 decoded, such as
    /// `blit image: 1, source: 5, ...`.
    #[serde(default)]
    pub commands: bool,
    /// Runs the program this many times, 2 to 10, and reports each work figure (per frame in the simulator, per
    /// terminal update in the game) as the median across the runs with its lowest and highest value, for
    /// comparisons that are robust to timing noise; the other figures are the first run's. Runs without breakpoints
    /// only; requires `performance`.
    pub repeat: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TestRunRequest {
    /// The program: `code`, `path`, or `project` with `entry`. With `code` and `project`, the snippet is a virtual
    /// `code.src` in the first entry's folder, or the folder of `entry`, with project imports, settings and assets.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// The cases, each a run of the program with its own `params` and input: from 1 to 50 with those of
    /// `cases_path`.
    #[serde(default)]
    pub cases: Vec<TestCase>,
    /// A JSON file of cases, relative to the current folder: an array of cases, or an object with `cases`. Its
    /// cases run before those of `cases`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub cases_path: Option<String>,
    /// Simulated-world seed text for every case; defaults to the nearest project's `run.seed`. A file outside a
    /// project uses `test`; `code` uses the current folder's project or `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Greybel features every case enables unless the case sets its own `features`; omit for all. Without
    /// `terminal-extension` the terminal is vanilla Grey Hack: `greybel.init` shows its "Press any key to continue"
    /// prompt and returns 0, command lines print as text, and nothing executes them. Use this to test a program's
    /// fallback when the terminal extension is unavailable.
    pub features: Option<Vec<Feature>>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout of each case in seconds, unless a case overrides it: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// Terminal text of failing cases, at most their last 20 lines: `auto` (default: `full`, or `text` when more
    /// than 8 lines are unreadable after removing rich-text tags and fragments, or consist mostly of tag text),
    /// `full`, `text` for only readable lines, or `none`.
    #[serde(default)]
    pub terminal: TerminalDetail,
    /// Runs every case in Grey Hack single-player instead of simulation when the server permits game access, one
    /// after another; cases with `keys` should set `keys_from` since the game's start-up time varies.
    #[serde(default)]
    pub in_game: bool,
    /// Also shows the terminal text of passing cases, as for failing ones, while writing cases.
    #[serde(default)]
    pub terminal_on_pass: bool,
    /// With `code` alone, also writes the current project's `build.assets` files and `build.pack` upload files;
    /// without it the run changes nothing in the world's asset folder. `code` with `project` and cases running files
    /// always write them.
    #[serde(default)]
    pub assets: bool,
}

/// One of the `programs` of `run`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GroupProgram {
    /// Name shown in the results; defaults to its number.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub name: Option<String>,
    /// The program: `code`, `path`, or `project` with `entry`. With `code` and `project`, the snippet is a virtual
    /// `code.src` in the first entry's folder, or the folder of `entry`, with project imports, settings and assets.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input`; in-game runs send them to the game as its terminal
    /// does for a player's keys. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous keyboard-reading poll, else the key still down; calls within 250 ms of that poll return an empty string without restarting the interval.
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

    fn is_debug(&self) -> bool {
        !self.breakpoints.is_empty() || !self.watch.is_empty() || self.max_stops.is_some()
    }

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
            ("locals", self.locals.is_some()),
            ("max_stops", self.max_stops.is_some()),
            ("report` or `screenshot", self.inspection.has_request()),
            (
                "terminal",
                self.inspection.terminal.terminal != TerminalDetail::Auto,
            ),
            ("performance", self.performance),
            ("function_limit", self.function_limit.is_some()),
            ("per_frame", self.per_frame),
            ("line_profile", self.line_profile),
            ("line_limit", self.line_limit.is_some()),
            ("frame_work", self.frame_work),
            ("repeat", self.repeat.is_some()),
            ("frames", self.frames.is_some()),
        ];

        if let Some((field, _)) = program_fields.into_iter().find(|(_, has_value)| *has_value) {
            return Err(RunError::ProgramField { field });
        }

        if let Some((field, _)) = single_fields.into_iter().find(|(_, has_value)| *has_value) {
            return Err(RunError::SingleProgramField { field });
        }

        Ok(())
    }
}

#[tool_router(router = run_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Runs GreyScript code or a file in a simulated Grey Hack world, or the game with `in_game`. With `code` and `project`, the snippet is a virtual `code.src` in the first entry's folder, or the folder of the entry chosen by `entry`; relative and absolute imports, project settings, assets and `build.pack` apply. A project's `build.assets` files and `build.pack` upload files are written into the world or game first; `code` alone writes them only with `assets: true` and otherwise never changes the world's asset folder. A run imports the `build.pack` modules its entries generate from the current PNG files and notes a project module that differs. Game execution never switches to simulation: without `--allow-game`, the call returns a tool error before starting; with access enabled but no responding hook, it returns the hook connection failure as a tool error. Uses preset `params`, preset input, and the project's `greybel.json` settings. Returns the world seed and scope, the final terminal text and exit status, and notes on rich-text tags Grey Hack shows as text; `terminal: \"none\"` omits the terminal text. `breakpoints` and `watch` report each stop's variables; `programs` runs several programs in one world; `report` adds counts and layout notes (`summary`), each line's styles (`styles`) or per-line geometry (`geometry`); `screenshot` adds a PNG of the terminal window, and `screenshot_path` saves it; `text_path` saves the printed lines with their tags, unwrapped; `frames` adds images of the terminal over time; `images: \"saved\"` omits inline images while saving and listing `screenshot_path` and `frames.folder`; `performance` adds frame figures, or terminal updates and their scene `Show` commands in-game, where profiling makes the run about 30–40% slower (45–50% with `line_profile`); `commands` lists the terminal-extension commands the program printed. `features` selects the Greybel features the run enables (default all); without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback. `get_shell(\"root\", \"test\")` is the local root shell."
    )]
    async fn run(
        &self,
        Parameters(params): Parameters<RunRequest>,
    ) -> Result<CallToolResult, RunError> {
        if !params.programs.is_empty() {
            params.verify_programs()?;

            let (text, world) = self.run_group(params).await?;

            return Ok(CallToolResult::success(vec![
                ContentBlock::text(text),
                ContentBlock::text(world),
            ]));
        }

        let is_debug = params.is_debug();

        if let Some(count) = params.repeat
            && (!params.performance
                || is_debug
                || !(WorkSpread::MIN_RUN_COUNT..=WorkSpread::MAX_RUN_COUNT).contains(&count))
        {
            return Err(RunError::Repeat);
        }

        let source = params.source.into_source()?;
        let include_assets = params.assets || source.has_project();
        let source = source.into_documents();
        let entry = source.0.clone();
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;
        let place = self.resolve_place(params.in_game)?;

        project.set_run(params.seed, params.params);
        project.set_features(params.features);
        project.select_assets(&source, include_assets);

        let timeout = Program::resolve_timeout(params.timeout_seconds);
        let keys = KeyInput::parse_key_presses(&params.keys, place, params.keys_from.clone())?;
        let program = Program::new(
            &project,
            source,
            place,
            params.variables,
            params.input,
            is_debug,
        )
        .with_keys(keys);
        let frame_config = params
            .frames
            .as_ref()
            .map(|frames| frames.resolve_config(params.inspection.images))
            .transpose()?;
        let program = match (params.performance, params.line_profile) {
            (true, true) => program.with_function_profile().with_line_profile(),
            (true, false) => program.with_function_profile(),
            (false, _) => program,
        };
        let program = if params.performance || frame_config.is_some() {
            program.with_frame_log()
        } else {
            program
        };
        let split_rule = program.split_rule;
        let inspection = params.inspection.into_inspection();
        let (width, height) = inspection.pixel_size();
        let program = program.with_terminal_size(width, height);
        let program = if inspection.screenshot || params.performance || frame_config.is_some() {
            program.with_game_capture(width, height, params.performance || frame_config.is_some())
        } else {
            program
        };
        let world = program.format_world(&self.runtime);
        let environment = program
            .describe_variables()
            .map(|variables| format!("\n{variables}"))
            .unwrap_or_default();
        let repeats: Vec<Program> = (1..params.repeat.unwrap_or(1))
            .map(|_| program.clone())
            .collect();
        let (stops, outcome) = if is_debug {
            let breakpoints = BreakpointRequest::group_by_file(params.breakpoints, &entry)?;
            let (stops, outcome) = DebugRun::new(
                breakpoints,
                params.watch,
                params.max_stops,
                params.locals.unwrap_or(true),
            )
            .run(&program, &self.runtime, timeout)
            .await
            .map_err(|failure| RunError::Launch { failure })?;

            (format!("{stops}\n\n"), outcome)
        } else {
            (String::new(), program.run(&self.runtime, timeout).await)
        };
        let mut summary = outcome
            .format_summary(timeout)
            .map_err(|failure| RunError::Launch {
                failure: failure.clone(),
            })?;

        if matches!(outcome.exit, Ok(Exit::Crash { .. }))
            && let Some(note) = inspection.describe_failure_images()
        {
            let _ = write!(summary, "\n{note}");
        }

        let (sections, image) = inspection.create_contents(
            &outcome.rich_lines,
            &outcome.region_frame,
            split_rule,
            outcome.excess_units,
            outcome.game_image.as_deref(),
        );
        let spread = if repeats.is_empty() {
            String::new()
        } else {
            let run_count = repeats.len() + 1;
            let mut estimates: Vec<GameEstimate> = outcome
                .frames
                .as_ref()
                .and_then(GameEstimate::new)
                .into_iter()
                .collect();

            for repeat in repeats {
                let outcome = repeat.run(&self.runtime, timeout).await;

                estimates.extend(outcome.frames.as_ref().and_then(GameEstimate::new));
            }

            WorkSpread::new(estimates, run_count, params.in_game).format()
        };
        let is_game_available = params.performance
            && !params.in_game
            && !params.line_profile
            && self.is_game_available().await;
        let performance = outcome
            .frames
            .as_ref()
            .filter(|_| params.performance)
            .map(|frames| {
                let functions = outcome
                    .function_profile
                    .as_ref()
                    .map(|table| {
                        let first_frame = frames.frames().first().map(|frame| frame.time);

                        format!(
                            "\n{}",
                            table.format(
                                params.function_limit,
                                params.per_frame,
                                first_frame,
                                Some(FrameWork::new(frames)),
                            )
                        )
                    })
                    .unwrap_or_default();
                let lines = match (&outcome.line_profile, params.line_profile) {
                    (Some(table), true) => format!(
                        "\nFrame times above include line profiling, which slows a run (about 2 to 3 times in the \
                         simulator, about 45–50% in the game together with function profiling); compare lines with \
                         each other and measure frame times without `line_profile`.\n{}",
                        table.format(params.line_limit)
                    ),
                    (None, true) => {
                        "\nLine times: none; an in-game line profile needs the current message hook.".to_owned()
                    }
                    (_, false) => String::new(),
                };

                let source = if frames.frames().iter().any(|frame| frame.image.is_some()) {
                    match frames.describe_image_coverage() {
                        Some(coverage) => format!("\nFrame images drawn by Grey Hack. {coverage}"),
                        None => "\nFrame images drawn by Grey Hack.".to_owned(),
                    }
                } else if let Some(Err(reason)) = outcome.game_image.as_deref() {
                    format!("\nFrame images drawn by the simulator: {reason}")
                } else {
                    String::new()
                };

                let speed = if params.in_game {
                    GameEstimate::new(frames)
                        .map(|estimate| estimate.format_game_work())
                        .unwrap_or_default()
                } else if params.line_profile {
                    "\nGrey Hack estimate omitted: line profiling slows the simulated run."
                        .to_owned()
                } else if is_game_available {
                    GameEstimate::new(frames).map_or_else(
                        GameEstimate::format_multipliers_brief,
                        |estimate| estimate.format_brief(),
                    )
                } else {
                    GameEstimate::new(frames)
                        .map_or_else(GameEstimate::format_multipliers, |estimate| {
                            estimate.format()
                        })
                };
                let work = if params.frame_work {
                    FrameWorkList::new(frames).format()
                } else {
                    String::new()
                };

                let layout = outcome
                    .layout_times
                    .format()
                    .map(|text| format!("\n{text}"))
                    .unwrap_or_default();
                let statistics = if params.in_game {
                    frames.format_terminal_update_statistics()
                } else {
                    frames.format_statistics()
                };
                let shows = if params.in_game {
                    outcome
                        .layout_times
                        .format_shows(
                            frames.next_number() - 1,
                            frames
                                .frames()
                                .last()
                                .map_or(Duration::ZERO, |frame| frame.time),
                        )
                        .map(|text| format!("\n{text}"))
                        .unwrap_or_default()
                } else {
                    String::new()
                };

                let overhead = if params.in_game {
                    GameEstimate::PROFILE_COST_NOTE
                } else {
                    ""
                };

                format!(
                    "\n\nPerformance:\n{statistics}{overhead}{}{shows}{speed}{spread}{work}{source}{layout}{functions}{lines}",
                    outcome.extension_use.format()
                )
            })
            .unwrap_or_default();

        let (frame_text, frame_images) = match (frame_config, &outcome.frames) {
            (Some(config), Some(frames)) => {
                let sheet = FrameSheet::new(
                    config,
                    split_rule,
                    inspection.width,
                    inspection.height,
                    inspection.image_transform,
                );
                let choice = sheet.select(&frames.list_images_from(1));
                let (mut text, images) = sheet.create_contents(choice, inspection.images).await;

                if frames.frames().iter().all(|frame| frame.image.is_none())
                    && let Some(Err(reason)) = outcome.game_image.as_deref()
                {
                    let _ = write!(text, "\nFrames drawn by the simulator: {reason}");
                }

                if !params.performance
                    && let Some(coverage) = frames.describe_image_coverage()
                {
                    let _ = write!(text, "\n{coverage}");
                }

                (text, images)
            }
            _ => (String::new(), Vec::new()),
        };
        let mut contents = vec![ContentBlock::text(format!(
            "{stops}{summary}{environment}{keys}{terminal}{sections}{performance}{commands}{frame_text}",
            commands = if params.commands {
                outcome.extension_use.command_log.format()
            } else {
                String::new()
            },
            keys = outcome
                .key_deliveries
                .as_ref()
                .filter(|_| !params.keys.is_empty())
                .map(|deliveries| format!("\n{deliveries}"))
                .unwrap_or_default(),
            terminal = inspection
                .terminal
                .select_text(&outcome.screen)
                .map(|screen| format!("\n\nTerminal:\n{screen}"))
                .unwrap_or_default()
        ))];

        contents.extend(image);
        contents.extend(frame_images);
        contents.push(ContentBlock::text(world));

        Ok(CallToolResult::success(contents))
    }

    #[tool(
        description = "Tests a GreyScript program in the simulated world, or Grey Hack with `in_game`: runs it once per case with the case's `params` and input (a case's `path` runs another file, so one cases file can test several programs), and checks the terminal text at exit against `expected_output`, `contains` and `excludes` and how the program ended. A case can override the global `timeout_seconds`. Returns the world seed and scope, which cases passed and, for each failing case, why and its terminal text; `terminal_on_pass` adds the terminal text of passing cases. `features` selects the Greybel features every case enables (default all), and a case's own `features` overrides it; without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback."
    )]
    async fn run_tests(
        &self,
        Parameters(params): Parameters<TestRunRequest>,
    ) -> Result<CallToolResult, RunError> {
        let mut cases = match params.cases_path.as_deref() {
            Some(path) => TestCase::read_file(path).map_err(|message| RunError::CaseFile {
                path: path.to_owned(),
                message,
            })?,
            None => Vec::new(),
        };

        cases.extend(params.cases);

        let terminal = params.terminal;
        let terminal_on_pass = params.terminal_on_pass;

        if cases.is_empty() || cases.len() > TestRunRequest::CASE_LIMIT {
            return Err(RunError::CaseCount);
        }

        let place = self.resolve_place(params.in_game)?;
        let mut include_assets = params.assets;
        let default_source = if cases.iter().all(|case| case.path.is_some()) {
            None
        } else {
            let source = params.source.into_source()?;

            include_assets |= source.has_project();

            Some(source.into_documents())
        };
        let mut results = Vec::new();
        let mut world = String::new();

        for (index, case) in cases.iter().enumerate() {
            let timeout = Program::resolve_timeout(case.timeout_seconds.or(params.timeout_seconds));
            let source = match (&case.path, &default_source) {
                (Some(path), _) => SourceDocument::from_path(path)?.into_documents(),
                (None, Some(source)) => source.clone(),
                (None, None) => unreachable!("a case without a path has the request's program"),
            };
            let mut case_project = RequestProject::open(&source.0, params.profile.as_deref())?;

            case_project.set_run(params.seed.clone(), None);
            case_project.set_features(case.features.clone().or_else(|| params.features.clone()));

            case_project.set_run(None, case.params.clone());
            case_project.select_assets(&source, include_assets);

            let program = Program::new(
                &case_project,
                source.clone(),
                place,
                params.variables.clone(),
                case.input.clone(),
                false,
            )
            .with_keys(KeyInput::parse_key_presses(
                &case.keys,
                place,
                case.keys_from.clone(),
            )?);

            let inspection = case.create_inspection();
            let program = match &inspection {
                Some(inspection) => {
                    let (width, height) = inspection.pixel_size();

                    program
                        .with_terminal_size(width, height)
                        .with_game_capture(width, height, false)
                }
                None => program,
            };

            if world.is_empty() {
                world = program.format_world(&self.runtime);
            }

            let split_rule = program.split_rule;
            let outcome = program.run(&self.runtime, timeout).await;
            let capture = inspection
                .map(|inspection| {
                    inspection
                        .create_contents(
                            &outcome.rich_lines,
                            &outcome.region_frame,
                            split_rule,
                            outcome.excess_units,
                            outcome.game_image.as_deref(),
                        )
                        .0
                })
                .unwrap_or_default();

            results.push(case.check(index, &outcome, timeout).with_capture(capture));
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(TestCase::format_summary(
                &results,
                terminal,
                terminal_on_pass,
            )),
            ContentBlock::text(world),
        ]))
    }
}

impl Server {
    async fn run_group(&self, params: RunRequest) -> Result<(String, String), RunError> {
        let mut group = ProgramGroup::default();

        for program in params.programs {
            let source = program.source.into_source()?.into_documents();
            let mut project = RequestProject::open(&source.0, params.profile.as_deref())?;

            project.set_run(params.seed.clone(), program.params);
            project.set_features(params.features.clone());
            group.add(
                program.name,
                Program::new(
                    &project,
                    source,
                    LaunchTarget::Simulation,
                    params.variables.clone(),
                    program.input,
                    false,
                )
                .with_keys(KeyInput::parse_key_presses(
                    &program.keys,
                    LaunchTarget::Simulation,
                    KeyClock::Start,
                )?),
                program.start_delay_seconds,
            );
        }

        let timeout = Program::resolve_timeout(params.timeout_seconds);
        let world = group.format_world(&self.runtime);

        group
            .run(&self.runtime, timeout)
            .await
            .map(|text| (text, world))
            .map_err(|failure| RunError::Launch { failure })
    }
}
