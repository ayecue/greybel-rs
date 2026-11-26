use duplex_driver_web::WorkerScope;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::protocol::io;
use crate::protocol::terminal::View;
use crate::service::TerminalService;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let scope = scope.await;
        let view = scope.create_channel::<View>();
        let page = scope.create_channel::<io::Page>();

        TerminalService::serve(&view, &page);
        view.close_event().await;
        drop(page);
    });
}
