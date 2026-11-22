//! Reports progress, a state line, output and a log line as a supervised program, then waits for the daemon to stop
//! it: the daemon tests' task-protocol program. With `ignore-stop`, it waits without ending.

use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

fn main() {
    let ignores_stop = std::env::args().any(|argument| argument == "ignore-stop");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let reporter = TaskReporter::from_env(&StreamDriver::from_stdio());

        reporter.progress("Creating files", Some((2, 5)));
        reporter.state("waits for the stop");
        reporter.output("hello");
        reporter.log("reported");
        reporter.stop_request().await;

        if ignores_stop {
            std::future::pending::<()>().await;
        }
    });
}
