use std::convert::Infallible;
use std::process::ExitCode;

use clap::Args;
use duplex_driver_process::Worker;
use greybel_daemon_client::TaskReporter;

use crate::Builder;

#[derive(Debug, Args)]
pub struct BuilderProgram {}

impl BuilderProgram {
    pub fn run(self) -> ExitCode {
        Worker::new().serve(|transport| async move {
            let reporter = TaskReporter::from_env(&transport);

            tokio::select! {
                () = Builder::new(&transport).serve() => {}
                () = reporter.await_stop_request() => {}
            }

            Ok::<(), Infallible>(())
        })
    }
}
