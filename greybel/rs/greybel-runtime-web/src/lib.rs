use std::rc::Rc;

use duplex_core::ChannelOptions;
use duplex_driver_web::{EventLoop, WorkerScope};
use greybel_daemon_client::{TaskReporter, WorkerParameterTable};
use greybel_runtime::Runtime;
use greyhack_terminal_text::Renderer;
use greyscript_intrinsics::ServerConnection;
use greyscript_intrinsics::protocol::World;
use wasm_bindgen::prelude::wasm_bindgen;

/// The runtime yields to the worker event loop to process host messages, including pause.
#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let parameters = WorkerParameterTable::accept();
    let scope = WorkerScope::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let parameters = parameters.await;
        let scope = scope.await;
        let _reporter = TaskReporter::from_parameters(&parameters, scope.transport());

        wasm_bindgen_futures::spawn_local(Renderer::new(scope.transport()).serve());

        let world = scope.find_port_transport::<World>().map(|transport| {
            ServerConnection::new(duplex_core::Channel::new(
                transport,
                ChannelOptions::default(),
            ))
        });
        let runtime = match world {
            Some(world) => Runtime::with_world(scope.transport(), world),
            None => Runtime::new(scope.transport()),
        };

        runtime
            .with_yielder(Rc::new(|| Box::pin(EventLoop::yield_now())))
            .serve()
            .await;
    });
}
