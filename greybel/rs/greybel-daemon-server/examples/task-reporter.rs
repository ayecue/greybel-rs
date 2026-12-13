use duplex_driver_stream::StreamDriver;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

fn main() {
    if std::env::args().any(|argument| argument == "sleep") {
        std::thread::sleep(std::time::Duration::from_secs(120));

        return;
    }

    let ignore_stop_flag = std::env::args().any(|argument| argument == "ignore-stop");
    let descendant_flag = std::env::args().any(|argument| argument == "spawn-descendant");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let reporter = TaskReporter::from_env(&StreamDriver::from_stdio());

        reporter.report_progress("Creating files", Some((2, 5)));
        reporter.report_state("waits for the stop");
        reporter.report_output("hello");
        reporter.report_log("reported");

        if descendant_flag {
            #[expect(
                clippy::zombie_processes,
                reason = "stopping the task ends the descendant"
            )]
            let descendant = std::process::Command::new(std::env::current_exe().expect("its path"))
                .arg("sleep")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("starts the descendant");

            reporter.report_log(&format!("descendant:{}", descendant.id()));
        }

        reporter.await_stop_request().await;

        if ignore_stop_flag {
            std::future::pending::<()>().await;
        }
    });
}
