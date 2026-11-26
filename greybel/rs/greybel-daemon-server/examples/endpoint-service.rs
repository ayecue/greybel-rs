//! Reports an endpoint with `Ready` and runs until it is stopped, as the daemon tests' service; with `quit`, it reports
//! a log line and ends without being ready.

use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

fn main() {
    if std::env::args().any(|argument| argument == "quit") {
        eprintln!("the service can't start");

        std::process::exit(3);
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let reporter = TaskReporter::from_env(&StreamDriver::from_stdio());

        reporter.ready(Some(&format!("127.0.0.1:{}", std::process::id())));
        reporter.stop_request().await;
    });
}
