use std::process::ExitCode;

use clap::Args;
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

use crate::Builder;

/// The `greybel-builder` program: serves one builder protocol session over stdin/stdout, as a task of the daemon or
/// for one editor. Ends when the editor closes the protocol or its input, or when the daemon stops it.
#[derive(Debug, Args)]
pub struct BuilderProgram {}

impl BuilderProgram {
    /// Serves the builder until it ends.
    #[must_use]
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
                () = reporter.stop_request() => {}
            }
        });

        ExitCode::SUCCESS
    }
}
