use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;

use clap::{Args, ValueEnum};
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{Place, Project};
use greybel_runtime::protocol::{Exit, Launch, LaunchFailure, SourceBreakpoint};
use greyhack_terminal_text::LineSplitRule;

use super::CommandRuntime;
use super::options::{
    MessageHook, ProjectOptions, ScreenshotOptions, Simulation, SourceOptions, VariableOptions,
    WorldOptions,
};
use crate::report::{Failure, Report};
use crate::terminal::{Debugger, RichTextScreen, TerminalLine, TerminalRuntime, TerminalSetup};

#[derive(Debug, Args)]
pub struct ExecuteCommand {
    #[command(flatten)]
    project: ProjectOptions,
    /// File to run [default: greybel.json's first entry].
    filepath: Option<PathBuf>,
    /// Program's `params` [default: greybel.json's].
    #[arg(short = 'p', long, num_args = 1..)]
    params: Option<Vec<String>>,
    /// Read the program's `params` from the terminal before execution.
    #[arg(short = 'i', long, conflicts_with = "params")]
    interactive: bool,
    /// Enable the terminal debugger and stop at `debugger` statements and breakpoints.
    #[arg(short = 'd', long)]
    debug: bool,
    /// Breakpoint, as `FILE:LINE`; implies `--debug`.
    #[arg(long = "break", value_name = "FILE:LINE")]
    breakpoints: Vec<String>,
    #[command(flatten)]
    simulation: Simulation,
    #[command(flatten)]
    world: WorldOptions,
    #[command(flatten)]
    variables: VariableOptions,
    #[command(flatten)]
    #[expect(
        dead_code,
        reason = "accepted as greybel-js accepts it: a run reports nothing but its failure"
    )]
    report: Report,
    /// Program execution environment.
    #[arg(
        long = "env-type",
        value_enum,
        ignore_case = true,
        default_value = "mock"
    )]
    env_type: EnvironmentType,
    #[command(flatten)]
    message_hook: MessageHook,
    /// Name of the binary the program runs as, in its home folder [default: myprogram].
    #[arg(long = "program-name", alias = "programName")]
    program_name: Option<String>,
    #[command(flatten)]
    sources: SourceOptions,
    #[command(flatten)]
    screenshot: ScreenshotOptions,
}

/// Program execution environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum EnvironmentType {
    /// Use a simulated Grey Hack world.
    Mock,
    /// Use Grey Hack's single-player game through its message hook.
    #[value(alias = "ingame")]
    InGame,
}

impl ExecuteCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let (launch, root, split_rule) = self.launch()?;
        let breakpoints = self.breakpoints().map_err(Failure::input)?;
        let capture = self.screenshot.capture();
        let setup = TerminalSetup {
            launcher: self.world.launcher()?,
            world: self.world.runtime_world()?,
            memory: Arc::default(),
            root,
            split_rule,
            capture: capture.clone(),
        };
        let exit = Self::run_program(runtime, launch, &breakpoints, setup);

        self.screenshot.write(capture.as_ref(), split_rule)?;

        Failure::of_exit(exit)
    }

    /// The launch, its project folder, and how its output splits long lines.
    fn launch(&self) -> Result<(Launch<'static>, Uri, LineSplitRule), Failure> {
        let (mut project, entry) = self.entry()?;
        let manifest = &mut project.manifest;

        self.sources.apply(manifest);
        self.simulation.apply(manifest);

        if let Some(name) = &self.program_name {
            manifest.run.program_name.clone_from(name);
        }

        if self.interactive {
            manifest.run.params = TerminalLine::new("Params: ")
                .read_words()
                .map_err(|error| Failure::input(ParameterError::Read(error)))?;
        } else if let Some(params) = &self.params {
            manifest.run.params.clone_from(params);
        }

        let place = match self.env_type {
            EnvironmentType::Mock => Place::Simulation,
            EnvironmentType::InGame => Place::Game {
                port: self.message_hook.port,
            },
        };
        let variables = self
            .variables
            .read(&project, &project.manifest.run.variables)?;

        let launch = project.launch(
            &entry,
            place,
            variables,
            self.debug || !self.breakpoints.is_empty(),
        );

        let root = project.root.clone().unwrap_or_else(|| {
            FsProvider::path(&entry)
                .and_then(|path| path.parent().map(FsProvider::uri))
                .unwrap_or_else(|| entry.clone())
        });

        Ok((
            launch,
            root,
            RichTextScreen::split_rule_of(project.manifest.run.line_limits.as_ref()),
        ))
    }

    /// File to run and its project: `filepath` in its project, or the first entry of the current folder's project.
    fn entry(&self) -> Result<(Project, Uri), Failure> {
        let Some(filepath) = &self.filepath else {
            let project = self.project.current_project()?;
            let entry = project
                .entries(&FsProvider::current_folder())
                .into_iter()
                .next();

            return entry.map(|entry| (project, entry)).ok_or_else(|| {
                Failure::input("Name the file to run, or the entries of greybel.json.")
            });
        };

        if !filepath.is_file() {
            return Err(Failure::input(format!(
                "{} isn't a file.",
                filepath.display()
            )));
        }

        let entry = FsProvider::uri(filepath);

        Ok((self.project.project_of(&entry)?, entry))
    }

    /// Convert `FILE:LINE` options into source breakpoints grouped by file URI.
    fn breakpoints(&self) -> Result<BTreeMap<String, Vec<SourceBreakpoint>>, BreakpointError> {
        let mut breakpoints: BTreeMap<String, Vec<SourceBreakpoint>> = BTreeMap::new();

        for breakpoint in &self.breakpoints {
            let (file, line) = breakpoint
                .rsplit_once(':')
                .and_then(|(file, line)| Some((file, line.parse::<u32>().ok()?)))
                .ok_or_else(|| BreakpointError::Invalid {
                    breakpoint: breakpoint.clone(),
                })?;

            breakpoints
                .entry(FsProvider::uri(Path::new(file)).to_string())
                .or_default()
                .push(SourceBreakpoint {
                    line,
                    condition: None,
                    hit_condition: None,
                    log_message: None,
                });
        }

        Ok(breakpoints)
    }

    /// Runs `launch` on `command_runtime` in the runtime of `setup` with `breakpoints`, serving the debugger at each
    /// stop.
    fn run_program(
        command_runtime: &CommandRuntime,
        launch: Launch<'static>,
        breakpoints: &BTreeMap<String, Vec<SourceBreakpoint>>,
        setup: TerminalSetup,
    ) -> Result<Exit, LaunchFailure> {
        command_runtime.block_on(async move {
            let (runtime, mut stops) = TerminalRuntime::start(setup, &launch.environment)
                .await
                .map_err(|error| LaunchFailure::Unreachable {
                    message: error.to_string(),
                })?;

            for (uri, breakpoints) in breakpoints {
                runtime.set_breakpoints(uri, breakpoints).await;
            }

            let debugger = Debugger::new(&runtime);
            let mut exit = pin!(runtime.launch(&launch));

            loop {
                tokio::select! {
                    exit = &mut exit => return exit,
                    Some(notice) = stops.recv() => debugger.serve(&notice).await,
                }
            }
        })
    }
}

/// Invalid breakpoint option error.
#[derive(Debug, thiserror::Error)]
enum BreakpointError {
    #[error("The breakpoint {breakpoint} isn't FILE:LINE.")]
    Invalid { breakpoint: String },
}

/// Program parameter read error.
#[derive(Debug, thiserror::Error)]
enum ParameterError {
    #[error("{0}")]
    Read(#[source] io::Error),
}
