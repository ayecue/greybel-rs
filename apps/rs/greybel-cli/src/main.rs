mod arguments;
mod command;
mod report;
mod terminal;
mod update;

use std::process::ExitCode;

use clap::Parser;
use command::{Cli, CommandRuntime};

fn main() -> ExitCode {
    let cli = Cli::parse_from(arguments::CommandLine::from_env().with_long_names());

    match CommandRuntime::new() {
        Ok(runtime) => cli.run(&runtime),
        Err(error) => {
            eprintln!("greybel can't start its runtime: {error}");

            ExitCode::FAILURE
        }
    }
}
