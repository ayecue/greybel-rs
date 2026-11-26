use std::process::ExitCode;

use clap::Args;
use tokio::task::LocalSet;

use crate::{LoopbackWorldServer, ServeOptions};

#[derive(Debug, Args)]
pub struct WorldServerProgram {
    #[command(flatten)]
    options: ServeOptions,
}

impl WorldServerProgram {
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
