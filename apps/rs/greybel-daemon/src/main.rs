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
