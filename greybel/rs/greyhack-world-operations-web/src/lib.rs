use std::rc::Rc;

use duplex_driver_web::WorkerScope;
use duplex_scheduler::WebScheduler;
use futures_util::StreamExt;
use greybel_daemon_client::{TaskReporter, WorkerLaunch};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_host::protocol::ResetFailure;
use greyhack_world_host::{ServeOptions, WorldGeneration, WorldHost, WorldSource};
use greyhack_world_operations::WorldServer;
use wasm_bindgen::prelude::wasm_bindgen;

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

    let launch = WorkerLaunch::accept();
    let mut connections = WorkerScope::listen();

    wasm_bindgen_futures::spawn_local(async move {
        let launch = launch.await;
        let options = ServeOptions::try_parse(&launch.arguments)
            .unwrap_or_else(|error| panic!("the world server's arguments are invalid: {error}"));
        let source = MemoryWorldSource { seed: options.seed };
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
        let reporter = TaskReporter::from_launch(&launch, first_connection.transport());

        host.attach(first_connection.transport());
        reporter.report_ready(None);

        while let Some(scope) = connections.next().await {
            host.attach(scope.transport());
        }
    });
}
