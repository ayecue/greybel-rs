//! Serves the daemon in a worker. The host first posts `{ greybelLauncher: [program names] }` with the launcher port,
//! on which it starts, connects and terminates the workers of the daemon's tasks; then each client connection is a
//! port the host opens, as duplex-driver-worker's `WorkerHost.open` does.

#![cfg(target_family = "wasm")]

use duplex_driver_web::WorkerScope;
use futures_util::StreamExt as _;
use greybel_daemon_server::{Daemon, WebDaemon};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let platform = WebDaemon::accept(env!("CARGO_PKG_VERSION"));
    let mut connections = WorkerScope::listen();

    wasm_bindgen_futures::spawn_local(async move {
        let daemon = Daemon::new(platform.await, None);

        wasm_bindgen_futures::spawn_local({
            let daemon = std::rc::Rc::clone(&daemon);

            async move {
                while let Some(scope) = connections.next().await {
                    daemon.attach(scope.transport().clone());
                }
            }
        });

        daemon.run().await;
    });
}
