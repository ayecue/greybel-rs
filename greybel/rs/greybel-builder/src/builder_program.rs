use std::process::ExitCode;

use clap::Args;
use duplex_driver_stream::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

use crate::Builder;

#[derive(Debug, Args)]
pub struct BuilderProgram {}

impl BuilderProgram {
    pub fn run(self) -> ExitCode {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        LocalSet::new().block_on(&runtime, async {
            let transport = StreamDriver::from_stdio();
            let reporter = TaskReporter::from_env(&transport);

            tokio::select! {
                () = Builder::new(&transport).serve() => {}
                () = reporter.await_stop_request() => {}
            }
        });

        ExitCode::SUCCESS
    }
}
