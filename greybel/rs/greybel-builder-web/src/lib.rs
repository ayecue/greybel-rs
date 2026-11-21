//! Hosts the builder in a browser worker, as a task of the web daemon when its parameters have a `task`. Module
//! startup accepts the host's worker scope and serves build requests on its transport.

use duplex_driver_web::WorkerScope;
use greybel_builder::Builder;
use greybel_daemon_client::{TaskReporter, WorkerParameterTable};
use wasm_bindgen::prelude::wasm_bindgen;

/// Installs panic reporting and handles build requests on the host's worker transport until the builder protocol
/// closes.
#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let parameters = WorkerParameterTable::accept();
    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let parameters = parameters.await;
        let scope = scope.await;
        let _reporter = TaskReporter::from_parameters(&parameters, scope.transport());

        Builder::new(scope.transport()).serve().await;
    });
}
