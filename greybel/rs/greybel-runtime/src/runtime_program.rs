use std::process::ExitCode;
use std::rc::Rc;

use clap::Args;
use duplex_core::Transport;
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::TaskReporter;
use scheduler::TokioScheduler;
use tokio::task::LocalSet;

use crate::{Runtime, WorldFactory, connect_over_tcp};

/// The `greybel-runtime` program: serves one editor runtime over stdin/stdout, as a task of the daemon or for one
/// editor. Ends when the editor closes the runtime protocol or its input, or when the daemon stops it. With
/// `--world <endpoint>`, programs run in that world server, which the daemon passes a runtime task.
#[derive(Debug, Args)]
pub struct RuntimeProgram {
    /// Endpoint of the world server to run programs in.
    #[arg(long, value_name = "ENDPOINT")]
    world: Option<String>,
}

/// Serves another protocol on a runtime program's transport.
type TransportAttachment = Box<dyn FnOnce(&Transport<StreamDriver>)>;

/// What a runtime program serves besides the runtime protocol.
#[derive(Default)]
pub struct RuntimeServices {
    /// Serves other protocols on the program's transport, such as a terminal renderer.
    attach: Option<TransportAttachment>,
    /// The worlds of programs run without `--world`; without, they run in Grey Hack only.
    worlds: Option<Rc<dyn WorldFactory<TokioScheduler>>>,
}

impl RuntimeServices {
    /// Serves other protocols on the program's transport with `attach`.
    #[must_use]
    pub fn with_attachment(
        mut self,
        attach: impl FnOnce(&Transport<StreamDriver>) + 'static,
    ) -> Self {
        self.attach = Some(Box::new(attach));

        self
    }

    /// Runs programs without `--world` in the worlds `worlds` generates.
    #[must_use]
    pub fn with_worlds(mut self, worlds: Rc<dyn WorldFactory<TokioScheduler>>) -> Self {
        self.worlds = Some(worlds);

        self
    }
}

impl RuntimeProgram {
    /// Serves the runtime with `services` until it ends.
    #[must_use]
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
            () = reporter.stop_request() => {}
        }

        ExitCode::SUCCESS
    }
}
