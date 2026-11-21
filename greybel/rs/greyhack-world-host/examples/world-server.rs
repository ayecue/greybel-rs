//! Serves a world as `greyhack-world-server` does, for tests that run the world servers of a daemon.

use std::process::ExitCode;

use clap::Parser;
use greyhack_world_host::WorldServerProgram;

#[derive(Parser)]
struct ExampleWorldServer {
    #[command(flatten)]
    program: WorldServerProgram,
}

fn main() -> ExitCode {
    ExampleWorldServer::parse().program.run()
}
