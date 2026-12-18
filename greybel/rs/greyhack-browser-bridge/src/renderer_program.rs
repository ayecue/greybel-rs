use std::convert::Infallible;
use std::path::PathBuf;
use std::pin::pin;
use std::process::ExitCode;
use std::time::Duration;

use clap::Args;
use duplex_core::{Channel, ChannelOptions, Transport};
use duplex_driver_process::Worker;
use duplex_driver_stream::StreamDriver;
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;

use crate::protocol::renderer::{Ready, Renderer, RendererNotification};
use crate::renderer::{Engine, Outbox, ParentWatch, RendererExit, Sandbox, Ultralight};

/// Errors before the protocol starts go to standard error.
#[derive(Debug, Args)]
pub struct RendererProgram {
    /// The plugin folder with Ultralight's libraries and `resources/`.
    folder: PathBuf,
}

impl RendererProgram {
    pub const EXECUTABLE: &str = "greyhack-browser-renderer";
    const FRAME_DURATION: Duration = Duration::from_micros(1_000_000 / 60);

    pub fn run(self) -> ExitCode {
        let folder = self.folder;

        ParentWatch::start();

        if let Err(error) = Sandbox::enter(&folder, &Engine::cache_folder()) {
            eprintln!("the sandbox failed: {error}");

            return RendererExit::Sandbox.into();
        }

        let ultralight = match Ultralight::load(&folder) {
            Ok(ultralight) => ultralight,
            Err(error) => {
                eprintln!("{error}");

                return RendererExit::Library.into();
            }
        };
        let Some(engine) = Engine::create(ultralight, folder) else {
            eprintln!("Ultralight created no renderer");

            return RendererExit::Renderer.into();
        };

        Worker::new().serve(|transport| Self::serve(engine, transport))
    }

    async fn serve(
        mut engine: Engine,
        transport: Transport<StreamDriver>,
    ) -> Result<(), Infallible> {
        let channel = Channel::<Renderer, _>::new(&transport, ChannelOptions::default());
        let (sender, mut notifications) = mpsc::unbounded_channel();
        let mut close = pin!(channel.close_event());
        let mut tick = tokio::time::interval(Self::FRAME_DURATION);

        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        RendererNotification::attach(&channel, move |notification| {
            let _ = sender.send(notification);
        });
        Outbox::push(Ready {});

        while Outbox::flush(&channel) {
            tokio::select! {
                notification = notifications.recv() => match notification {
                    Some(notification) => engine.handle(notification),
                    None => break,
                },
                _ = tick.tick(), if engine.has_views() => engine.render(),
                _ = &mut close => break,
            }
        }

        Ok(())
    }
}
