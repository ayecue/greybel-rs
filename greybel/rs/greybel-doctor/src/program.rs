use std::process::ExitCode;

use clap::Args;
use duplex_driver_stream::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

use crate::server::{DoctorServer, ServerOptions};

/// The `greybel-doctor` program: serves the doctor protocol on its standard input and output, as a task of the daemon.
#[derive(Debug, Args)]
pub struct DoctorProgram {}

impl DoctorProgram {
    pub fn run(self, version: &str) -> ExitCode {
        let Some(program_folder) = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(ToOwned::to_owned))
        else {
            eprintln!("this program's folder is unknown");

            return ExitCode::FAILURE;
        };
        let options = ServerOptions {
            version: version.to_owned(),
            program_folder,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        LocalSet::new().block_on(&runtime, async {
            let transport = StreamDriver::from_stdio();
            let reporter = TaskReporter::from_env(&transport);

            tokio::select! {
                () = DoctorServer::new(&transport, options).serve() => {}
                () = reporter.await_stop_request() => {}
            }
        });

        ExitCode::SUCCESS
    }
}
