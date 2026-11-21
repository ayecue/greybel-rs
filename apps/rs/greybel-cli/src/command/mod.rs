//! greybel-js-compatible CLI subcommands.

mod build;
mod daemon;
mod execute;
mod import;
mod init;
mod mcp;
mod options;
mod repl;
mod runtime;
mod skill;
mod toolchain;
mod ui;
mod update;
mod world;

use std::process::ExitCode;

use clap::{CommandFactory as _, Parser, Subcommand};

pub use runtime::CommandRuntime;

use crate::update::UpdateReminder;

#[derive(Debug, Parser)]
#[command(name = "greybel", version, about = "Tools for GreyScript")]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Creates a project's greybel.json with its schema and entry file.
    Init(init::InitCommand),
    /// Transpiles GreyScript files with their imports, then writes installers and in-game builds.
    Build(build::BuildCommand),
    /// Copies files into Grey Hack without transformation.
    Import(import::ImportCommand),
    /// Runs a GreyScript program in a simulated world or Grey Hack.
    Execute(execute::ExecuteCommand),
    /// Evaluates entered GreyScript code in a simulated Grey Hack world.
    Repl(repl::ReplCommand),
    /// Launches the web editor.
    Ui(ui::UiCommand),
    /// Exposes greybel tools to models over the Model Context Protocol on stdin/stdout.
    Mcp(mcp::McpCommand),
    /// Installs Agent Skills that show agents how to use the MCP tools.
    Skill(skill::SkillCommand),
    /// Serves or resets the simulated world shared by commands and editors on this machine.
    World(world::WorldCommand),
    /// Serves or stops the daemon that starts and supervises the programs of Greybel's apps on this machine.
    Daemon(daemon::DaemonCommand),
    /// Lists the tasks of the daemon: builds, runs and other programs of Greybel's apps.
    Ps(daemon::TaskListCommand),
    /// Ends a task of the daemon.
    Stop(daemon::TaskStopCommand),
    /// Lists, installs and removes the versions of greybel that the daemon starts programs from.
    Toolchain(toolchain::ToolchainCommand),
    /// Sets up Grey Hack for the message hook: BepInEx, the hook plugin and its port.
    Setup(greyhack_setup::cli::SetupCli),
    /// Updates greybel to its newest release.
    Update(update::UpdateCommand),
}

impl Cli {
    /// Runs the selected command on `runtime` and reports failures; without a command, prints help.
    pub fn run(self, runtime: &CommandRuntime) -> ExitCode {
        let Some(command) = self.command else {
            return match Self::command().print_help() {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        };

        let reminder = command
            .reminds_of_updates()
            .then(UpdateReminder::new)
            .flatten();

        if let Some(reminder) = &reminder {
            reminder.refresh();
        }

        let code = command.run(runtime);

        if let Some(notice) = reminder.as_ref().and_then(UpdateReminder::notice) {
            eprintln!("{notice}");
        }

        code
    }
}

impl Command {
    /// Whether the command reminds of a newer greybel: not `mcp`, whose output a model reads, nor `update`, `world`
    /// and `daemon`.
    fn reminds_of_updates(&self) -> bool {
        !matches!(
            self,
            Self::Mcp(_) | Self::Update(_) | Self::World(_) | Self::Daemon(_)
        )
    }

    /// Runs the command, with `runtime` for the futures it awaits; a failure is reported on stderr, except by `setup`,
    /// which reports its own.
    fn run(self, runtime: &CommandRuntime) -> ExitCode {
        let result = match self {
            Self::Init(command) => command.run(),
            Self::Build(command) => command.run(runtime),
            Self::Import(command) => command.run(runtime),
            Self::Execute(command) => command.run(runtime),
            Self::Repl(command) => command.run(runtime),
            Self::Ui(command) => command.run(),
            Self::Mcp(command) => command.run(runtime),
            Self::Skill(command) => command.run(),
            Self::World(command) => command.run(runtime),
            Self::Daemon(command) => command.run(runtime),
            Self::Ps(command) => command.run(runtime),
            Self::Stop(command) => command.run(runtime),
            Self::Toolchain(command) => command.run(runtime),
            Self::Setup(arguments) => return arguments.run(),
            Self::Update(command) => command.run(),
        };

        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(failure) => {
                failure.report();

                ExitCode::FAILURE
            }
        }
    }
}
