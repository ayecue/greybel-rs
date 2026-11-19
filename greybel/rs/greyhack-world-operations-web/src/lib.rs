//! Hosts a world server in a worker. The `seed` parameter of the scope's `location` selects the world seed,
//! defaulting to `test`. Every host connection is attached, including the initial scope.

use std::rc::Rc;

use duplex_driver_web::WorkerScope;
use futures_util::StreamExt;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use scheduler::WebScheduler;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::Url;

/// Fallback seed when the worker URL omits `seed`.
const DEFAULT_SEED: &str = "test";

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let mut connections = WorkerScope::listen();

    wasm_bindgen_futures::spawn_local(async move {
        let world = World::from_seed(&seed(), &PlayerOptions::default())
            .await
            .expect("the world generates");
        let server = WorldServer::new(world, Rc::new(WebScheduler))
            .await
            .expect("the server restores payments");

        while let Some(scope) = connections.next().await {
            server.attach(scope.transport());
        }
    });
}

/// Reads `seed` from the scope's `location.href`, falling back to `DEFAULT_SEED`. Read without a type check, as a
/// Node worker's scope provides `location` without being a `WorkerGlobalScope`.
fn seed() -> String {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("location"))
        .and_then(|location| js_sys::Reflect::get(&location, &JsValue::from_str("href")))
        .ok()
        .and_then(|href| href.as_string())
        .and_then(|href| Url::new(&href).ok())
        .and_then(|url| url.search_params().get("seed"))
        .unwrap_or_else(|| DEFAULT_SEED.to_owned())
}
