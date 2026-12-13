use std::process::ExitCode;
use std::rc::Rc;

use clap::Args;
use duplex_core::Transport;
use duplex_driver_stream::StreamDriver;
use duplex_scheduler::TokioScheduler;
use greybel_daemon_client::TaskReporter;
use tokio::task::LocalSet;

use crate::{Runtime, WorldFactory, connect_over_tcp};

#[derive(Debug, Args)]
pub struct RuntimeProgram {
    /// Endpoint of the world server to run programs in.
    #[arg(long, value_name = "ENDPOINT")]
    world: Option<String>,
}

type TransportAttachment = Box<dyn FnOnce(&Transport<StreamDriver>)>;

#[derive(Default)]
pub struct RuntimeServices {
    attach: Option<TransportAttachment>,
    worlds: Option<Rc<dyn WorldFactory<TokioScheduler>>>,
}

impl RuntimeServices {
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
    pub fn run(self, services: RuntimeServices) -> ExitCode {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        LocalSet::new().block_on(&runtime, self.serve(services))
    }

    async fn serve(self, services: RuntimeServices) -> ExitCode {
        let transport = StreamDriver::from_stdio();
        let reporter = TaskReporter::from_env(&transport);

        if let Some(attach) = services.attach {
            attach(&transport);
        }

        let runtime = match (self.world, services.worlds) {
            (Some(endpoint), _) => match connect_over_tcp(&endpoint).await {
                Ok(world) => Runtime::with_world(&transport, world),
                Err(error) => {
                    eprintln!("the world server at {endpoint} is unreachable: {error}");

                    return ExitCode::FAILURE;
                }
            },
            (None, Some(worlds)) => Runtime::with_world_factory(&transport, worlds),
            (None, None) => Runtime::new(&transport),
        };

        tokio::select! {
            () = runtime.serve() => {}
            () = reporter.await_stop_request() => {}
        }

        ExitCode::SUCCESS
    }
}
