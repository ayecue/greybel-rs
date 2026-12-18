use duplex_driver_web::WorkerScope;
use greybel_builder::Builder;
use greybel_daemon_client::{TaskReporter, WorkerLaunch};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let launch = WorkerLaunch::accept();
    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let launch = launch.await;
        let scope = scope.await;
        let _reporter = TaskReporter::from_launch(&launch, scope.transport());

        Builder::new(scope.transport()).serve().await;
    });
}
