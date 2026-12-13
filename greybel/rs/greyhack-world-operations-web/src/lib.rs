use std::rc::Rc;

use duplex_driver_web::WorkerScope;
use duplex_scheduler::WebScheduler;
use futures_util::StreamExt;
use greybel_daemon_client::{TaskReporter, WorkerParameterTable};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_host::protocol::ResetFailure;
use greyhack_world_host::{WorldGeneration, WorldHost, WorldSource};
use greyhack_world_operations::WorldServer;
use wasm_bindgen::prelude::wasm_bindgen;

const DEFAULT_SEED: &str = "test";

struct MemoryWorldSource {
    seed: String,
}

impl MemoryWorldSource {
    async fn generate(&self) -> Result<WorldServer, String> {
        let world = World::from_seed(&self.seed, &PlayerOptions::default())
            .await
            .map_err(|error| error.to_string())?;

        WorldServer::new(world, Rc::new(WebScheduler))
            .await
            .map_err(|error| error.to_string())
    }
}

impl WorldSource for MemoryWorldSource {
    fn regenerate(&self) -> WorldGeneration<'_> {
        Box::pin(async move {
            self.generate()
                .await
                .map_err(|message| ResetFailure::Generation { message })
        })
    }
}

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerScope::report_panics();

    let parameters = WorkerParameterTable::accept();
    let mut connections = WorkerScope::listen();

    wasm_bindgen_futures::spawn_local(async move {
        let parameters = parameters.await;
        let source = MemoryWorldSource {
            seed: parameters.get("seed").unwrap_or(DEFAULT_SEED).to_owned(),
        };
        let world = source.generate().await.expect("the world generates");
        let host = WorldHost::new(
            source.seed.clone(),
            world,
            Box::new(source),
            WebScheduler,
            Box::new(|| {}),
        );
        let Some(first_connection) = connections.next().await else {
            return;
        };
        let reporter = TaskReporter::from_parameters(&parameters, first_connection.transport());

        host.attach(first_connection.transport());
        reporter.report_ready(None);

        while let Some(scope) = connections.next().await {
            host.attach(scope.transport());
        }
    });
}
