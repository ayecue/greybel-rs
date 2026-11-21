use std::collections::BTreeMap;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;

use clap::Args;
use greybel_core::{Dialect, ErrorCode, ParserOptions};
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Place;
use greybel_runtime::protocol::{Exit, LaunchFailure};

use super::CommandRuntime;
use super::options::{ProjectOptions, Simulation, SourceOptions, WorldOptions};
use crate::report::Failure;
use crate::terminal::{RichTextScreen, TerminalLine, TerminalRuntime, TerminalSetup};

/// Virtual REPL filename; relative imports use the current directory.
const REPL_FILE: &str = "repl.src";

/// Startup REPL program that hits `debugger` so entered code resumes the same program state.
const REPL_PROGRAM: &str = "debugger";

const PROMPT: &str = "> ";
const CONTINUATION_PROMPT: &str = "... ";

#[derive(Debug, Args)]
pub struct ReplCommand {
    #[command(flatten)]
    project: ProjectOptions,
    #[command(flatten)]
    simulation: Simulation,
    #[command(flatten)]
    sources: SourceOptions,
    #[command(flatten)]
    world: WorldOptions,
}

impl ReplCommand {
    /// Evaluates input in a persistent program until stdin EOF, `exit`, or program termination.
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let entry = FsProvider::uri(Path::new(REPL_FILE));
        let memory = Arc::new(BTreeMap::from([(entry.clone(), REPL_PROGRAM.to_owned())]));
        let mut project = self.project.current_project()?;

        self.sources.apply(&mut project.manifest);
        self.simulation.apply(&mut project.manifest);

        let variables = project.read_variables(
            &FsProvider::current_folder(),
            &project.manifest.run.variables,
            FsProvider::text,
        );
        let launch = project.launch(&entry, Place::Simulation, variables, true);
        let split_rule = RichTextScreen::split_rule_of(project.manifest.run.line_limits.as_ref());
        let input = ReplInput::new(ParserOptions {
            strict_mode: project.manifest.strict_mode,
            syntax_features: project.manifest.syntax.features(),
            ..ParserOptions::new(Dialect::GreyScript)
        });

        let setup = TerminalSetup {
            launcher: self.world.launcher()?,
            world: self.world.runtime_world()?,
            memory,
            root: FsProvider::current_folder(),
            split_rule,
            capture: None,
        };

        Failure::of_exit(runtime.block_on(async move {
            let (controller, mut stops) = TerminalRuntime::start(setup, &launch.environment)
                .await
                .map_err(|error| LaunchFailure::Unreachable {
                    message: error.to_string(),
                })?;
            let mut exit = pin!(controller.launch(&launch));

            tokio::select! {
                exit = &mut exit => return exit,
                _ = stops.recv() => {}
            }

            println!("GreyScript REPL: enter code to run it, `exit` to end.");

            while let Some(code) = input.read().await {
                if code == "exit" {
                    break;
                }

                tokio::select! {
                    exit = &mut exit => return exit,
                    evaluation = controller.evaluate(code) => match evaluation {
                        Ok(Some(evaluation)) if evaluation.type_name != "null" => {
                            println!("{}", evaluation.value);
                        }
                        Ok(_) => {}
                        Err(failure) => eprintln!("{failure}"),
                    },
                }
            }

            controller.terminate();

            match exit.await {
                Ok(Exit::Termination) => Ok(Exit::Completion),
                exit => exit,
            }
        }))
    }
}

/// Reads the code of the REPL from the terminal, line by line until it is complete.
struct ReplInput {
    parser: ParserOptions,
}

impl ReplInput {
    const fn new(parser: ParserOptions) -> Self {
        Self { parser }
    }

    /// Reads complete code across lines or until an empty line. Returns `None` for EOF before code;
    /// otherwise, EOF yields the accumulated code.
    async fn read(&self) -> Option<String> {
        let mut code = String::new();

        loop {
            let prompt = if code.is_empty() {
                PROMPT
            } else {
                CONTINUATION_PROMPT
            };
            let Some(line) = TerminalLine::new(prompt).read().await else {
                return (!code.is_empty()).then_some(code);
            };

            let line = line.trim_end_matches(['\n', '\r']);

            if line.trim().is_empty() {
                if code.is_empty() {
                    continue;
                }

                return Some(code);
            }

            if !code.is_empty() {
                code.push('\n');
            }

            code.push_str(line);

            if !self.is_unfinished(&code) {
                return Some(code);
            }
        }
    }

    /// Checks whether an unclosed block or comment, or an end-of-input parser error, requires another line for
    /// `code`.
    fn is_unfinished(&self, code: &str) -> bool {
        let Err(error) = greybel_core::parse(code, self.parser.clone()) else {
            return false;
        };

        match error.code() {
            ErrorCode::UnclosedBlock | ErrorCode::UnclosedBlockComment => true,
            ErrorCode::ExpectedToken
            | ErrorCode::ExpectedExpression
            | ErrorCode::ExpectedCondition
            | ErrorCode::UnexpectedToken => error.span.start as usize >= code.trim_end().len(),
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "tests/repl.rs"]
mod tests;
