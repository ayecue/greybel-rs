use std::process::ExitCode;

use clap::Parser;
use greybel_daemon_server::DaemonProgram;

#[derive(Parser)]
struct ExampleDaemon {
    #[command(flatten)]
    program: DaemonProgram,
}

fn main() -> ExitCode {
    ExampleDaemon::parse().program.run("0.0.1")
}
