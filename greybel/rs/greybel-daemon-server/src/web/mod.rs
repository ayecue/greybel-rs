//! A daemon in a web worker: clients connect with ports the worker's host opens, and programs run as web workers that
//! the host starts for the daemon from its program table (`greybel-runtime`, `greybel-builder`,
//! `greyhack-world-server`, …). A service, such as a world server, accepts the connections the daemon passes it, so
//! it has no endpoint.

mod launcher;

use std::path::PathBuf;
use std::rc::Rc;

use duplex_core::Transport;
use duplex_driver_web::PostMessage;
use futures_channel::mpsc;
use futures_util::future::LocalBoxFuture;
use launcher::WorkerLauncher;
use scheduler::WebScheduler;
use wasm_bindgen::JsCast;
use web_sys::{MessageChannel, MessagePort};

use crate::protocol::server::{DaemonInfo, StartFailure, TaskDescription};
use crate::{
    ConnectionPolicy, DaemonReplacement, Platform, ProgramEnd, ProgramInstance, ProgramLauncher,
    ProgramLocation, ServiceLink, Unavailable,
};

/// The platform of a daemon in a web worker.
pub struct WebDaemon {
    launcher: Rc<WorkerLauncher>,
    version: String,
}

impl WebDaemon {
    /// The daemon of the worker's host, after the host transfers the launcher port; call during module
    /// initialization. `version` is the version of the daemon's build.
    pub fn accept(version: &str) -> impl Future<Output = Self> + use<> {
        let launcher = WorkerLauncher::accept();
        let version = version.to_owned();

        async move {
            Self {
                launcher: Rc::new(launcher.await),
                version,
            }
        }
    }

    /// The query parameters of a worker for `arguments`: `--name value` gives `name=value`, `--name` alone `name=`.
    fn parameters(arguments: &[String]) -> Vec<(String, String)> {
        let mut parameters = Vec::new();
        let mut arguments = arguments.iter().peekable();

        while let Some(argument) = arguments.next() {
            let Some(name) = argument.strip_prefix("--") else {
                continue;
            };
            let value = arguments
                .next_if(|value| !value.starts_with("--"))
                .cloned()
                .unwrap_or_default();

            parameters.push((name.to_owned(), value));
        }

        parameters
    }

    fn spawn_failure(message: &str) -> StartFailure {
        StartFailure::Spawn {
            message: format!("the host of the daemon can't start the worker: {message}"),
        }
    }

    fn channel() -> Result<MessageChannel, StartFailure> {
        MessageChannel::new().map_err(|_| StartFailure::Spawn {
            message: "this scope can't create message channels".to_owned(),
        })
    }
}

impl Platform for WebDaemon {
    type Driver = PostMessage;

    fn scheduler(&self) -> WebScheduler {
        WebScheduler
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "milliseconds since the epoch are positive and below 2^53"
    )]
    fn now(&self) -> u64 {
        js_sys::Date::now() as u64
    }

    fn connection_policy(&self) -> &dyn ConnectionPolicy {
        self
    }

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = PostMessage> {
        self
    }

    fn replacement(&self) -> Result<&dyn DaemonReplacement, Unavailable> {
        Err(Unavailable::new(
            "this daemon is part of its page; reload the page to update it",
        ))
    }
}

impl ConnectionPolicy for WebDaemon {
    /// The host of the worker decides who connects.
    fn admits(&self, _token: &str) -> bool {
        true
    }

    fn info(&self) -> DaemonInfo {
        DaemonInfo {
            version: self.version.clone(),
            pid: 0,
            program_folder: String::new(),
            toolchain_folder: None,
        }
    }
}

impl ProgramLauncher for WebDaemon {
    type Driver = PostMessage;

    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>> {
        Box::pin(async move {
            if task.toolchain.is_some() {
                return Err(StartFailure::Toolchain {
                    message: "this daemon installs no toolchains".to_owned(),
                });
            }

            if !self.launcher.has_program(&task.program) {
                return Err(StartFailure::UnknownProgram {
                    program: task.program.clone(),
                    program_folder: String::new(),
                });
            }

            Ok(ProgramLocation {
                path: PathBuf::from(&task.program),
                toolchain_version: None,
            })
        })
    }

    /// Starts the program as a worker of the host, with a port to each service for the protocol it speaks with it.
    fn launch(
        &self,
        task: u64,
        program: &ProgramLocation,
        description: &TaskDescription,
        services: &[ServiceLink],
    ) -> Result<ProgramInstance<PostMessage>, StartFailure> {
        let main = Self::channel()?;
        let mut relays = Vec::with_capacity(services.len());

        for link in services {
            let connection = Self::channel()?;

            self.launcher
                .connect(link.service, &connection.port1())
                .map_err(|message| Self::spawn_failure(&message))?;
            relays.push((link.channel, connection.port2()));
        }

        let mut parameters = Self::parameters(&description.arguments);

        parameters.push(("task".to_owned(), task.to_string()));

        let end = self
            .launcher
            .launch(
                task,
                &program.path.to_string_lossy(),
                &parameters,
                &main.port2(),
                &relays,
            )
            .map_err(|message| Self::spawn_failure(&message))?;
        let port: MessagePort = main.port1();
        let (_text_sender, text) = mpsc::unbounded();
        let launcher = Rc::clone(&self.launcher);

        Ok(ProgramInstance {
            pid: None,
            transport: Some(PostMessage::create_transport(port.unchecked_into())),
            text,
            end: Box::pin(async move {
                end.await.unwrap_or(ProgramEnd::Failure {
                    message: "the host of the daemon closed".to_owned(),
                })
            }),
            kill: Box::new(move || launcher.terminate(task)),
        })
    }

    /// Has the host pass the service's worker a port for the connection.
    fn connect_service<'a>(
        &'a self,
        task: u64,
        _endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<Transport<PostMessage>, String>> {
        Box::pin(async move {
            let connection = Self::channel().map_err(|failure| format!("{failure:?}"))?;

            self.launcher.connect(task, &connection.port1())?;

            let port: MessagePort = connection.port2();

            Ok(PostMessage::create_transport(port.unchecked_into()))
        })
    }

    fn ends_on_request(&self) -> bool {
        false
    }
}
