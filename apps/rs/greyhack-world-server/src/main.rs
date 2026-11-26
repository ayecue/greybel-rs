use std::process::ExitCode;

use clap::Parser;
use greyhack_world_host::WorldServerProgram;

#[derive(Parser)]
#[command(name = "greyhack-world-server")]
struct GreyhackWorldServer {
    #[command(flatten)]
    program: WorldServerProgram,
}

fn main() -> ExitCode {
    GreyhackWorldServer::parse().program.run()
}
