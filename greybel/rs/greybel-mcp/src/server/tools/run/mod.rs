mod debugger;
mod frame_work;
mod game_estimate;
mod program_group;
mod test_case;
mod work_spread;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use debugger::DebugRun;
use frame_work::FrameWorkList;
pub(in crate::server::tools) use game_estimate::GameEstimate;
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, GameWindowCover, LaunchFailure};
use greyhack_script_window::{WindowEventClock, WindowEventEntry};
use program_group::ProgramGroup;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use test_case::TestCase;
use work_spread::WorkSpread;

use crate::server::Server;
use crate::server::program::{FrameScreenshot, FrameSheet, FrameWork, Program, WindowReport};
use crate::server::request::{
    BreakpointRequest, Feature, FramesRequest, ImageDetail, InspectionRequest, KeyClock, KeyInput,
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
    /// client. Each has its own `params`, input, keys and start delay; the result lists each program's exit and
    /// terminal. Game execution, debugging, output capture (`report`, `screenshot`, `screenshot_path`, `text_path` or
    /// `compare_image`), `terminal` values other than `auto`, profiling options, `repeat` and `frames` require one
    /// program.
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
    /// The result lists each key by the text `poll_input` returns with the keyboard-reading polls that returned it;
    /// in-game runs list when each key was sent, since the game doesn't report which polls read it. Listed times count
    /// from the program's start, as frame times do, and the list says when the `keys_from` output came.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What `keys` times count from: `start` (default), `first_output`, the program's first frame: visible text or a
    /// scene shown by `Show`, not terminal-extension probes, requests or other commands, or `{"output": "text"}`, the
    /// first output after which the terminal shows that text, matched against the visible text without rich-text tags;
    /// the last two suit in-game runs whose start-up time varies. When it never comes, the result says no key was sent.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// A player's actions in the program's script windows (`create_window`), each through the window's client rules
    /// as in Grey Hack: `set` types into text fields without an event, `click` clicks a button, `change` sets a
    /// checkbox, dropdown or list, `submit` submits a text field, `close` closes the window, at `at_seconds` after
    /// `window_events_from` or at the program's `at_wait`-th `wait_event`/`poll_event` read (simulated runs). An action
    /// a player couldn't do, on a missing, hidden or disabled widget or one of the wrong kind, is refused and
    /// reported. The window sends at most one event every 200 ms, drops an event equal to the queued one and retains
    /// at most 16. Each event is for the first window the program shows, or its `window`-th.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from: `window` (default), each event's window appearing (the first window
    /// shown, or the event's `window`-th), `{"window_text": "text"}`, the first time that window shows the text,
    /// `start`, `first_output` or `{"output": "text"}`.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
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
    /// Adds images of frames, the terminal after each output batch or, in-game, each game frame that drew output: a
    /// contact sheet, or `separate` images. In-game, each image Grey Hack draws lengthens its game frame (about 10 ms
    /// in a 1000 × 600 window, 25 ms maximised); after each image it skips images for four times its time, and the
    /// result states their time.
    pub frames: Option<FramesRequest>,
    /// Adds performance figures: frames in simulated runs or game frames that drew output in-game, their intervals and
    /// output size, and in simulated and in-game runs the calls, self time, total time and waiting time of each
    /// function. In-game runs also report scene `Show` commands in total and per game frame, game frames that showed
    /// several prints at once, text layout time, and terminal-extension command decoding and execution time. In-game
    /// profiling makes the program's work about 30–40% slower (45–50% with `line_profile`), so measure the program's
    /// frame times without it; Grey Hack's game frames are not slowed unless `frames` adds images.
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
    /// comparisons that are robust to timing noise; the other figures are the first run's. Requires `performance`;
    /// cannot be combined with `breakpoints`, `watch` or `max_stops`.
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
    /// Terminal window width in pixels of every case unless a case sets its own: default 1000, from 100 to 4000. It
    /// sets the size `greybel:terminal` reports, where screenshots and image comparisons wrap lines, and in-game
    /// the size Grey Hack lays out the program's terminal at; `doctor`'s `terminalAreaText` gives a
    /// player's window sizes.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels of every case unless a case sets its own: default 600, from 100 to 4000.
    pub window_height: Option<u16>,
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
    /// A player's actions in the program's script windows (`create_window`), each through the window's client rules
    /// as in Grey Hack: `set` types into text fields without an event, `click` clicks a button, `change` sets a
    /// checkbox, dropdown or list, `submit` submits a text field, `close` closes the window, at `at_seconds` after
    /// `window_events_from` or at the program's `at_wait`-th `wait_event`/`poll_event` read (simulated runs). An action
    /// a player couldn't do, on a missing, hidden or disabled widget or one of the wrong kind, is refused and
    /// reported. The window sends at most one event every 200 ms, drops an event equal to the queued one and retains
    /// at most 16. Each event is for the first window the program shows, or its `window`-th.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from: `window` (default), each event's window appearing (the first window
    /// shown, or the event's `window`-th), `{"window_text": "text"}`, the first time that window shows the text,
    /// `start`, `first_output` or `{"output": "text"}`.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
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
            ("window_events", !self.window_events.is_empty()),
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
        description = "Runs a GreyScript `code`, `path`, or `project` program in the simulated world, or in Grey Hack with `in_game`. `code` may combine with `project` to use an entry's folder, imports, settings, assets and packs. Returns the exit status, world details and terminal text. Supports preset input and keys, a player's actions in script windows (`window_events`; the result reports each window, its events and an image of the last one), concurrent `programs`, breakpoints and watch expressions, reports (`report`: `summary`, `styles`, `geometry` or `lines`), screenshots, saved text and images, frame images, performance profiles and terminal-extension command logs. A `build.pack` module that differs from what its files generate is noted once per module until that changes. Game execution never switches to simulation."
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

        let is_implicit = params.source.is_implicit();
        let source = params.source.into_source()?;
        let entry_note = ProgramSelection::describe_implicit_entry(&source)
            .filter(|_| is_implicit)
            .map(|note| format!("\n{note}"))
            .unwrap_or_default();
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
        .with_keys(keys)
        .with_window_events(&params.window_events, &params.window_events_from)?;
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
        let program = if frame_config.is_some() {
            program.with_game_capture(width, height, true)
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

        let window_cover = outcome.describe_window_cover();
        let has_frame_report =
            outcome.frames.is_some() && (params.performance || frame_config.is_some());

        if !has_frame_report && let Some(note) = &window_cover {
            let _ = write!(summary, "\n{note}");
        }

        let (sections, image) = inspection.create_contents(
            &outcome.rich_lines,
            &outcome.region_layout,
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

                let metrics = [
                    outcome.game_frame_metrics.format(),
                    outcome.game_frame_metrics.format_captures(),
                ]
                .into_iter()
                .flatten()
                .fold(String::new(), |mut text, section| {
                    let _ = write!(text, "\n{section}");

                    text
                });
                let statistics = if params.in_game {
                    frames.format_game_frame_statistics()
                } else {
                    frames.format_statistics()
                };
                let shows = if params.in_game {
                    outcome
                        .game_frame_metrics
                        .format_shows(frames.next_number() - 1)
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
                let cover = window_cover
                    .as_ref()
                    .map(|note| format!("\n{note}"))
                    .unwrap_or_default();

                format!(
                    "\n\nPerformance:\n{statistics}{overhead}{cover}{}{shows}{speed}{spread}{work}{source}{metrics}{functions}{lines}",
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
                let choice = sheet.select_from(
                    frames,
                    1,
                    FrameScreenshot::new(outcome.screenshot_frame, outcome.game_image.as_deref()),
                );
                let (mut text, images) = sheet
                    .create_contents(choice, inspection.images, outcome.window.as_ref())
                    .await;

                if frames.frames().iter().all(|frame| frame.image.is_none())
                    && let Some(Err(reason)) = outcome.game_image.as_deref()
                {
                    let _ = write!(text, "\nFrames drawn by the simulator: {reason}");
                }

                if !params.performance {
                    if let Some(coverage) = frames.describe_image_coverage() {
                        let _ = write!(text, "\n{coverage}");
                    }

                    if let Some(captures) = outcome.game_frame_metrics.format_captures() {
                        let _ = write!(text, "\n{captures}");
                    }

                    if let Some(note) = &window_cover {
                        let _ = write!(text, "\n{note}");
                    }
                }

                (text, images)
            }
            _ => (String::new(), Vec::new()),
        };
        let window_image = outcome
            .window
            .as_ref()
            .filter(|_| inspection.images == ImageDetail::Inline)
            .and_then(WindowReport::draw_last_window);
        let mut contents = vec![ContentBlock::text(format!(
            "{stops}{summary}{entry_note}{environment}{keys}{windows}{terminal}{sections}{performance}{commands}{frame_text}",
            windows = outcome
                .window
                .as_ref()
                .map(|report| format!("\n\n{}", report.text()))
                .unwrap_or_default(),
            commands = if params.commands {
                outcome.extension_use.command_log.format()
            } else {
                String::new()
            },
            keys = outcome
                .key_clock_failure
                .as_ref()
                .or(outcome.key_deliveries.as_ref())
                .filter(|_| !params.keys.is_empty())
                .map(|text| format!("\n{text}"))
                .unwrap_or_default(),
            terminal = inspection
                .terminal
                .select_text(&outcome.screen)
                .map(|screen| format!("\n\nTerminal:\n{screen}"))
                .unwrap_or_default()
        ))];

        contents.extend(image);
        contents
            .extend(window_image.map(|png| ContentBlock::image(STANDARD.encode(png), "image/png")));
        contents.extend(frame_images);
        contents.push(ContentBlock::text(world));

        Ok(CallToolResult::success(contents))
    }

    #[tool(
        description = "Tests a GreyScript program in the simulated world, or Grey Hack with `in_game`: runs it once per case with the case's `params` and input (a case's `path` runs another file, so one cases file can test several programs), and checks the terminal text at exit against `expected_output`, `contains` and `excludes`, the script window against `expected_window` and the window events the program took against `expected_events`, and how the program ended. A case can override the global `timeout_seconds`. Returns the world seed and scope, which cases passed and, for each failing case, why, its keys by the text `poll_input` returns with the keyboard-reading polls that returned them (in Grey Hack, the times they were sent) and its terminal text; `terminal_on_pass` adds the terminal text of passing cases. `features` selects the Greybel features every case enables (default all), and a case's own `features` overrides it; without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback. `window_width` and `window_height` set the terminal window of every case, as for `run`, and a case's own values override them."
    )]
    async fn run_tests(
        &self,
        Parameters(params): Parameters<TestRunRequest>,
    ) -> Result<CallToolResult, RunError> {
        let mut cases =
            match params.cases_path.as_deref() {
                Some(path) => TestCase::read_file(path, self.tool_router.get("run_tests"))
                    .map_err(|message| RunError::CaseFile {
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
        let mut entry_note = None;
        let default_source = if cases.iter().all(|case| case.path.is_some()) {
            None
        } else {
            let is_implicit = params.source.is_implicit();
            let source = params.source.into_source()?;

            include_assets |= source.has_project();

            if is_implicit {
                entry_note = ProgramSelection::describe_implicit_entry(&source);
            }

            Some(source.into_documents())
        };
        let mut results = Vec::new();
        let mut world = String::new();
        let mut window_cover: Option<GameWindowCover> = None;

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
            )?)
            .with_window_events(&case.window_events, &case.window_events_from)?;

            if case.expected_events.is_some() && program.is_game() {
                return Err(RequestError::GameWindowEvents.into());
            }

            let window = case.select_window_size(params.window_width, params.window_height);
            let inspection = case.create_inspection(window);
            let (width, height) = (u32::from(window.0), u32::from(window.1));
            let program = program.with_terminal_size(width, height);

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
                            &outcome.region_layout,
                            split_rule,
                            outcome.excess_units,
                            outcome.game_image.as_deref(),
                        )
                        .0
                })
                .unwrap_or_default();

            if let Some(cover) = &outcome.window_cover {
                window_cover = Some(window_cover.map_or(*cover, |total| total.add(cover)));
            }

            let window_capture = case.capture_window(&outcome);
            let capture = match (capture.is_empty(), window_capture.is_empty()) {
                (_, true) => capture,
                (true, false) => window_capture,
                (false, false) => format!("{capture}\n{window_capture}"),
            };

            results.push(case.check(index, &outcome, timeout).with_capture(capture));
        }

        let mut summary =
            TestCase::format_summary(&results, entry_note.as_deref(), terminal, terminal_on_pass);

        if let Some(note) = window_cover
            .as_ref()
            .and_then(GameWindowCover::describe_runs)
        {
            let _ = write!(summary, "\n\n{note}");
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary),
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
                )?)
                .with_window_events(&program.window_events, &program.window_events_from)?,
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
