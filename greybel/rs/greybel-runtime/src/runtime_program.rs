use std::process::ExitCode;
use std::rc::Rc;

use clap::Args;
use duplex_core::Transport;
use duplex_driver_process::Worker;
use duplex_driver_stream::StreamDriver;
use duplex_scheduler::TokioScheduler;
use greybel_daemon_client::TaskReporter;

use crate::{Runtime, WorldFactory, connect_over_tcp};

#[derive(Debug, Args)]
pub struct RuntimeProgram {
    /// Endpoint of the world server to run programs in.
    #[arg(long, value_name = "ENDPOINT")]
    world: Option<String>,
}

type TransportAttachment = Box<dyn FnOnce(&Transport<StreamDriver>)>;

#[derive(Default)]
pub struct RuntimeServiceContainer {
    attach: Option<TransportAttachment>,
    worlds: Option<Rc<dyn WorldFactory<TokioScheduler>>>,
}

impl RuntimeServiceContainer {
    #[must_use]
    pub fn with_attachment(
        mut self,
        attach: impl FnOnce(&Transport<StreamDriver>) + 'static,
    ) -> Self {
        self.attach = Some(Box::new(attach));

        self
    }

    #[must_use]
    pub fn with_worlds(mut self, worlds: Rc<dyn WorldFactory<TokioScheduler>>) -> Self {
        self.worlds = Some(worlds);

        self
    }
}

impl RuntimeProgram {
    pub fn run(self, services: RuntimeServiceContainer) -> ExitCode {
        Worker::new().serve(|transport| self.serve(services, transport))
    }

    async fn serve(
        self,
        services: RuntimeServiceContainer,
        transport: Transport<StreamDriver>,
    ) -> Result<(), String> {
        let reporter = TaskReporter::from_env(&transport);

        if let Some(attach) = services.attach {
            attach(&transport);
        }

        let runtime = match (self.world, services.worlds) {
            (Some(endpoint), _) => match connect_over_tcp(&endpoint).await {
                Ok(world) => Runtime::with_world(&transport, world),
                Err(error) => {
                    return Err(format!(
                        "the world server at {endpoint} is unreachable: {error}"
                    ));
                }
            },
            (None, Some(worlds)) => Runtime::with_world_factory(&transport, worlds),
            (None, None) => Runtime::new(&transport),
        };

        tokio::select! {
            () = runtime.serve() => {}
            () = reporter.await_stop_request() => {}
        }

        Ok(())
    }
}
