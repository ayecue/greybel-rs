mod game;
mod router;

use std::path::{Path, PathBuf};

use duplex_core::{Channel, ChannelOptions, Driver, Responder, Transport};
use greyhack_setup::Platform;
use router::{CheckerHandler, Request};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::data_folder::DataFolder;
use crate::doctor::Doctor;
use crate::options::DoctorOptions;
use crate::protocol::{Checker, CheckerRouter as _, DoctorContext, DoctorFailure, Progress};
use crate::report::{DoctorReport, Fix};

#[derive(Debug, Clone)]
pub struct ServerOptions {
    pub version: String,
    pub program_folder: PathBuf,
}

/// Serves the doctor protocol one request at a time; checks and changes run on a blocking thread.
pub struct DoctorServer<D: Driver> {
    channel: Channel<Checker, D>,
    options: ServerOptions,
    requests: UnboundedReceiver<Request>,
}

impl<D: Driver> DoctorServer<D> {
    #[must_use]
    pub fn new(transport: &Transport<D>, options: ServerOptions) -> Self {
        let channel = Channel::new(transport, ChannelOptions::default());
        let (sender, requests) = mpsc::unbounded_channel();

        CheckerHandler { requests: sender }.attach(&channel);

        Self {
            channel,
            options,
            requests,
        }
    }

    pub async fn serve(self) {
        let Self {
            channel,
            options,
            mut requests,
        } = self;
        let responses = async {
            while let Some(request) = requests.recv().await {
                match request {
                    Request::Check(context, responder) => {
                        let options = Self::create_options(&options, context);

                        Self::settle(
                            responder,
                            Self::run(&channel, move |_| Ok(Doctor::new(options?).check())).await,
                        );
                    }
                    Request::Fix(fix, context, responder) => {
                        let options = Self::create_options(&options, context);

                        Self::settle(
                            responder,
                            Self::run(&channel, move |progress| {
                                Self::apply(&Doctor::new(options?), &fix, progress)
                            })
                            .await,
                        );
                    }
                    Request::DescribeGame(game, responder) => Self::settle(
                        responder,
                        Self::run(&channel, move |_| {
                            game::GameSetup::describe(game.as_deref().map(Path::new))
                        })
                        .await,
                    ),
                    Request::ChangeGame(game, change, responder) => Self::settle(
                        responder,
                        Self::run(&channel, move |progress| {
                            game::GameSetup::change(
                                game.as_deref().map(Path::new),
                                &change,
                                progress,
                            )
                        })
                        .await,
                    ),
                }
            }
        };

        tokio::select! {
            () = responses => {}
            _ = channel.close_event() => {}
        }
    }

    fn create_options(
        server: &ServerOptions,
        context: DoctorContext,
    ) -> Result<DoctorOptions, DoctorFailure> {
        let platform = Platform::detect().map_err(|error| DoctorFailure::Failure {
            message: error.to_string(),
        })?;
        let defaults = DoctorOptions::new(Some(&server.version), platform);
        let toolchain_folder = context
            .toolchain_folder
            .map_or(defaults.toolchain_folder.clone(), PathBuf::from);

        Ok(DoctorOptions {
            program_folder: Some(server.program_folder.clone()),
            can_update_greybel: false,
            data_folders: DataFolder::locate(&toolchain_folder),
            toolchain_folder,
            daemon_port: context.daemon_port,
            game: context.game.map(PathBuf::from),
            ..defaults
        })
    }

    fn apply(
        doctor: &Doctor,
        fix: &Fix,
        progress: &mut dyn FnMut(String),
    ) -> Result<DoctorReport, DoctorFailure> {
        let refusal = match fix {
            Fix::UpdateDaemon { .. } => {
                Some("This doctor runs in the daemon, so it can't replace the daemon.")
            }
            Fix::StopDaemon { .. } => {
                Some("This doctor runs in the daemon, so it can't stop the daemon.")
            }
            Fix::UpdateGreybel { .. } => Some("These programs are updated with their editor."),
            _ => None,
        };

        if let Some(message) = refusal {
            return Err(DoctorFailure::Unavailable {
                message: message.to_owned(),
            });
        }

        doctor
            .apply(fix, crate::TaskPolicy::Retain, progress)
            .map_err(|error| DoctorFailure::Failure {
                message: error.to_string(),
            })?;

        Ok(doctor.check())
    }

    async fn run<T: Send + 'static>(
        channel: &Channel<Checker, D>,
        work: impl FnOnce(&mut dyn FnMut(String)) -> Result<T, DoctorFailure> + Send + 'static,
    ) -> Result<T, DoctorFailure> {
        let (sender, mut texts) = mpsc::unbounded_channel::<String>();
        let task = tokio::task::spawn_blocking(move || {
            work(&mut |text| {
                let _ = sender.send(text);
            })
        });

        while let Some(text) = texts.recv().await {
            let _ = channel.send(&Progress { text: text.into() });
        }

        task.await.unwrap_or_else(|error| {
            Err(DoctorFailure::Failure {
                message: error.to_string(),
            })
        })
    }

    fn settle<R>(responder: Responder<R, DoctorFailure>, result: Result<R, DoctorFailure>) {
        match result {
            Ok(response) => responder.respond(response),
            Err(failure) => responder.fail(failure),
        }
    }
}
