use std::ffi::OsString;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use duplex_core::Transport;
use duplex_driver_stdio::StreamDriver;
use futures_util::future::LocalBoxFuture;
use greybel_data_manager::DataManager;
use greybel_toolchain::{ReleaseFeed, ToolchainStore};
use scheduler::TokioScheduler;
use tokio::net::TcpListener;

use super::launch::{DaemonLaunch, DaemonProcess};
use super::locator::ProgramLocator;
use super::port_listener::PortListener;
use super::process::ProgramProcess;
use crate::protocol::host::UpdateFailure;
use crate::protocol::server::{
    DaemonInfo, StartFailure, TaskDescription, ToolchainFailure, ToolchainInfo,
    ToolchainLookupFailure, ToolchainRequest,
};
use crate::{
    ConnectionPolicy, Daemon, DaemonAccess, DaemonReplacement, Platform, ProgramInstance,
    ProgramLauncher, ProgramLocation, ServiceLink, ToolchainInstallation, ToolchainProvider,
    Unavailable, UpdateTarget,
};

/// Where a machine's daemon listens, which programs it starts and when it stops.
#[derive(Debug, Clone)]
pub struct NativeOptions {
    /// Loopback port, 0 for a free one, and the token file to write.
    pub access: DaemonAccess,
    /// Time without connections and running tasks before the daemon stops; `None` runs until `Shutdown`.
    pub idle_timeout: Option<Duration>,
    /// Folder of the programs tasks without a toolchain start.
    pub program_folder: PathBuf,
    /// Store of the toolchain versions that tasks with a toolchain start from; `None` refuses them.
    pub toolchains: Option<ToolchainStore>,
    /// Version of the daemon's toolchain.
    pub version: String,
}

impl NativeOptions {
    /// The daemon of `access` that starts the programs of `program_folder`, and toolchain versions from
    /// `toolchain_folder`, else `toolchains` in the data folder, which it installs from the release feed. `version` is
    /// the version of the daemon's toolchain.
    #[must_use]
    pub fn standard(
        access: DaemonAccess,
        idle_timeout: Option<Duration>,
        program_folder: PathBuf,
        toolchain_folder: Option<PathBuf>,
        version: &str,
    ) -> Self {
        let user_agent = format!("greybel/{version}");

        Self {
            access,
            idle_timeout,
            program_folder,
            toolchains: toolchain_folder
                .or_else(|| DataManager::user().map(|manager| manager.toolchains_folder()))
                .map(|folder| ToolchainStore::new(folder, ReleaseFeed::new(), &user_agent)),
            version: version.to_owned(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("port {port} can't be used: {source}")]
    Bind {
        port: u16,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    Output(#[source] io::Error),
    #[error("the token file {} can't be written: {source}", path.display())]
    Token {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// The platform of a machine's daemon: processes, the token check and the toolchain store.
pub struct NativeDaemon {
    locator: ProgramLocator,
    /// Token a client opens connections with.
    token: String,
    version: String,
    scheduler: TokioScheduler,
    /// The bound port and the token file, which the daemon an update starts takes over.
    access: DaemonAccess,
    idle_timeout: Option<Duration>,
    port: PortListener,
}

impl NativeDaemon {
    /// Listens on `options.access.port` of the loopback address, writes the token file, prints the port on the first
    /// output line, and serves until `Shutdown` or the idle timeout. Ends every task before returning.
    ///
    /// # Errors
    ///
    /// Returns failures to bind the port, write the token file or print the port.
    pub async fn serve(options: NativeOptions) -> Result<(), ServeError> {
        let listener = TcpListener::bind(("127.0.0.1", options.access.port))
            .await
            .map_err(|source| ServeError::Bind {
                port: options.access.port,
                source,
            })?;
        let port = listener.local_addr().map_err(ServeError::Output)?.port();
        let (port_listener, accept_loop) = PortListener::new(listener, port);
        let token = options
            .access
            .write_token()
            .map_err(|source| ServeError::Token {
                path: options.access.token_file.clone(),
                source,
            })?;
        let locator = ProgramLocator::new(options.program_folder, options.toolchains);
        // Locks the version the daemon is from against removal by other daemons while it serves.
        let _version_lease = locator.lease(&options.version);
        let daemon = Daemon::new(
            Self {
                locator,
                token,
                version: options.version.clone(),
                scheduler: TokioScheduler::new(),
                access: DaemonAccess {
                    port,
                    token_file: options.access.token_file.clone(),
                },
                idle_timeout: options.idle_timeout,
                port: port_listener,
            },
            options.idle_timeout,
        );
        let mut stdout = io::stdout();

        daemon.platform().locator.prune(vec![options.version]).await;

        writeln!(stdout, "{port}")
            .and_then(|()| stdout.flush())
            .map_err(ServeError::Output)?;

        tokio::select! {
            () = accept_loop.run(Rc::clone(&daemon)) => {}
            () = daemon.run() => {}
        }

        Ok(())
    }
}

impl Platform for NativeDaemon {
    type Driver = StreamDriver;

    fn scheduler(&self) -> TokioScheduler {
        self.scheduler.clone()
    }

    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| {
                u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
            })
    }

    fn connection_policy(&self) -> &dyn ConnectionPolicy {
        self
    }

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = StreamDriver> {
        self
    }

    fn toolchains(&self) -> Result<&dyn ToolchainProvider, Unavailable> {
        Ok(self)
    }

    fn replacement(&self) -> Result<&dyn DaemonReplacement, Unavailable> {
        Ok(self)
    }

    fn close_listener(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(self.port.release())
    }
}

impl ConnectionPolicy for NativeDaemon {
    fn admits(&self, token: &str) -> bool {
        self.token == token
    }

    fn info(&self) -> DaemonInfo {
        DaemonInfo {
            version: self.version.clone(),
            pid: std::process::id(),
            program_folder: self.locator.program_folder().display().to_string(),
            toolchain_folder: self
                .locator
                .toolchain_folder()
                .map(|folder| folder.display().to_string()),
        }
    }
}

impl ProgramLauncher for NativeDaemon {
    type Driver = StreamDriver;

    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>> {
        Box::pin(async move {
            Ok(self
                .locator
                .locate(
                    &task.program,
                    task.toolchain.as_ref(),
                    task.program_folder.as_deref(),
                    ToolchainInstallation::Install,
                )
                .await?)
        })
    }

    /// Starts the program as a process; services are reached at the endpoints in its arguments.
    fn launch(
        &self,
        task: u64,
        program: &ProgramLocation,
        description: &TaskDescription,
        _services: &[ServiceLink],
    ) -> Result<ProgramInstance<StreamDriver>, StartFailure> {
        let folder = description.folder.as_deref().map(Path::new);

        if let Some(folder) = folder
            && !folder.is_dir()
        {
            return Err(StartFailure::MissingFolder {
                folder: folder.display().to_string(),
            });
        }

        let lease = program
            .toolchain_version
            .as_deref()
            .and_then(|version| self.locator.lease(version));
        let mut instance = ProgramProcess::start(
            &program.path,
            &description.arguments,
            folder,
            description.stdio,
            task,
        )
        .map_err(|error| StartFailure::Spawn {
            message: error.to_string(),
        })?;
        let end = instance.end;

        instance.end = Box::pin(async move {
            let end = end.await;

            drop(lease);

            end
        });

        Ok(instance)
    }

    fn connect_service<'a>(
        &'a self,
        _task: u64,
        endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<Transport<StreamDriver>, String>> {
        Box::pin(async move {
            let endpoint = endpoint.ok_or("the service reported no endpoint")?;
            let stream = tokio::net::TcpStream::connect(endpoint.trim())
                .await
                .map_err(|error| format!("{endpoint} can't be reached: {error}"))?;

            StreamDriver::from_tcp(stream).map_err(|error| error.to_string())
        })
    }
}

impl ToolchainProvider for NativeDaemon {
    fn list(&self) -> LocalBoxFuture<'_, Vec<ToolchainInfo>> {
        Box::pin(self.locator.list())
    }

    fn program_path<'a>(
        &'a self,
        program: &'a str,
        toolchain: &'a ToolchainRequest,
        installation: ToolchainInstallation,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainLookupFailure>> {
        Box::pin(async move {
            let location = self
                .locator
                .locate(program, Some(toolchain), None, installation)
                .await?;

            Ok(ToolchainInfo {
                version: location.toolchain_version.unwrap_or_default(),
                program_path: location.path.display().to_string(),
                last_use: 0,
            })
        })
    }

    fn remove<'a>(
        &'a self,
        version: &'a str,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainFailure>> {
        Box::pin(self.locator.remove(version))
    }

    fn prune(&self, versions_in_use: Vec<String>) -> LocalBoxFuture<'_, ()> {
        Box::pin(self.locator.prune(versions_in_use))
    }
}

impl DaemonReplacement for NativeDaemon {
    fn resolve<'a>(
        &'a self,
        version: Option<&'a str>,
        requirement: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<UpdateTarget, UpdateFailure>> {
        Box::pin(async move {
            let target_version = self
                .locator
                .resolve_update_version(version, requirement)
                .await?;

            if target_version == self.version {
                let program =
                    std::env::current_exe().map_err(|error| UpdateFailure::Unavailable {
                        message: format!("the daemon's own program is unknown: {error}"),
                    })?;

                return Ok(UpdateTarget {
                    version: target_version,
                    program,
                });
            }

            self.locator.install_daemon(&target_version).await
        })
    }

    fn replace<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> LocalBoxFuture<'a, Result<u32, UpdateFailure>> {
        Box::pin(async move {
            let arguments: Vec<OsString> = self
                .locator
                .toolchain_folder()
                .map(|folder| {
                    vec![
                        OsString::from("--toolchains"),
                        folder.as_os_str().to_owned(),
                    ]
                })
                .unwrap_or_default();
            let process = DaemonProcess::new(
                &target.program,
                arguments,
                self.idle_timeout.unwrap_or(Duration::ZERO),
            );

            self.port.release().await;

            let failure = match process.start(&self.access).await {
                Ok(DaemonLaunch {
                    port: Some(_),
                    pid: Some(pid),
                    ..
                }) => return Ok(pid),
                Ok(DaemonLaunch {
                    port: Some(_),
                    pid: None,
                    log,
                }) => format!(
                    "greybel {} exited right after it listened; see {}",
                    target.version,
                    log.display()
                ),
                Ok(DaemonLaunch { log, .. }) => {
                    format!(
                        "greybel {} didn't start; see {}",
                        target.version,
                        log.display()
                    )
                }
                Err(error) => format!("{} can't start: {error}", target.program.display()),
            };

            let rebind = match self.access.store_token(&self.token) {
                Ok(()) => self.port.bind().await,
                Err(error) => Err(error),
            };

            match rebind {
                Ok(()) => Err(UpdateFailure::Replacement { message: failure }),
                Err(error) => Err(UpdateFailure::Replacement {
                    message: format!("{failure}; the daemon stops: {error}"),
                }),
            }
        })
    }
}
