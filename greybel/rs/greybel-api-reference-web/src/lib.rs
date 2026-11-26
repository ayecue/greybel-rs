use duplex_driver_web::WorkerScope;
use greybel_api_reference::Documentation;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let scope = scope.await;

        Documentation::new(scope.transport()).serve().await;
    });
}
