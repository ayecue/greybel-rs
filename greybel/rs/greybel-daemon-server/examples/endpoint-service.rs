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

    let is_slow = std::env::args().any(|argument| argument == "slow");

    LocalSet::new().block_on(&runtime, async {
        let reporter = TaskReporter::from_env(&StreamDriver::from_stdio());

        if is_slow {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        reporter.report_ready(Some(&format!("127.0.0.1:{}", std::process::id())));
        reporter.await_stop_request().await;
    });
}
