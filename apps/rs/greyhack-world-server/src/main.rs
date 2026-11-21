//! The `greyhack-world-server` program: serves a world through TCP on 127.0.0.1, reports its endpoint to the daemon
//! that started it or prints the port on the first output line, then serves until it is stopped, stdin closes or,
//! with `--idle-timeout`, no runtime was connected for that long.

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
