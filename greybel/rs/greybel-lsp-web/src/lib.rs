mod language_server;
pub mod protocol;

use duplex_driver_web::WorkerScope;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::language_server::LanguageServer;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        LanguageServer::serve(&scope.await.create_channel());
    });
}
