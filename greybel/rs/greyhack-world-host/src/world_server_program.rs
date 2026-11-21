use std::process::ExitCode;

use clap::Args;
use tokio::task::LocalSet;

use crate::{LoopbackWorldServer, ServeOptions};

/// The `greyhack-world-server` program: serves a world through TCP on 127.0.0.1, reports its endpoint to the daemon
/// that started it or prints the port on the first output line, then serves until it is stopped, its input closes or,
/// with `--idle-timeout`, no runtime was connected for that long.
#[derive(Debug, Args)]
pub struct WorldServerProgram {
    #[command(flatten)]
    options: ServeOptions,
}

impl WorldServerProgram {
    /// Serves the world until the server ends.
    #[must_use]
    pub fn run(self) -> ExitCode {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("{error}");

                return ExitCode::FAILURE;
            }
        };

        match LocalSet::new().block_on(&runtime, LoopbackWorldServer::serve(self.options)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }
}
