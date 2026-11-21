//! The `greybel-daemon` program: serves the machine's daemon on a loopback port, prints the port on the first output
//! line, and runs until it is stopped, updated or idle.

use std::process::ExitCode;

use clap::Parser;
use greybel_daemon_server::DaemonProgram;

#[derive(Parser)]
#[command(name = "greybel-daemon", version = env!("GREYBEL_TOOLCHAIN_VERSION"))]
struct GreybelDaemon {
    #[command(flatten)]
    program: DaemonProgram,
}

fn main() -> ExitCode {
    GreybelDaemon::parse()
        .program
        .run(env!("GREYBEL_TOOLCHAIN_VERSION"))
}
