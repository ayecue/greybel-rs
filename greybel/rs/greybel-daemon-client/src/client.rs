//! Connects to a machine's daemon, starting it when none runs.

use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, ErrorCode, Transport};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    Attach, AttachFailure, Client, ConnectService, DaemonCredentials, DaemonInfo, Describe, Detach,
    FindToolchain, List, OpenWorkspace, ProgramPath, RelayChannel, RemoveToolchain, Service,
    ServiceConnectionFailure, ServiceInfo, ServiceStopFailure, Start, StartFailure, Stop,
    StopService, TaskDescription, TaskFailure, TaskInfo, TaskLookupFailure, TaskOverview,
    ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest, Toolchains, Watch,
    Workspace, Workspaces,
};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::acknowledgement::{Acknowledgement, OpenFailure};
use crate::host::DaemonHostClient;
use crate::token::TokenHandshake;
use crate::{DaemonCommand, Incompatibility, UpdateRefusal};

/// Time the daemon has to respond.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);

/// Reason the daemon can't be used.
#[derive(Debug, thiserror::Error)]
pub enum ConnectFailure {
    #[error("no daemon runs on port {port}")]
    Absent { port: u16 },
    #[error("{0}")]
    Incompatible(Incompatibility),
    #[error("{0}")]
    UpdateRefusal(UpdateRefusal),
    #[error("port {port} is used by a program other than the Greybel daemon")]
    NotDaemon { port: u16 },
    /// The connection closed before the daemon acknowledged it, as when the daemon stops listening to stop.
    #[error("the daemon on port {port} closed the connection while it stopped")]
    Shutdown { port: u16 },
    #[error("the daemon on port {port} refused the token of {}; another user's daemon may run there", token_file.display())]
    Denial {
        port: u16,
        token_file: std::path::PathBuf,
    },
    #[error("the daemon's token file {} can't be read: {source}", token_file.display())]
    Token {
        token_file: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the daemon couldn't start: {source}")]
    Spawn {
        #[source]
        source: std::io::Error,
    },
    #[error("the daemon stopped while starting; see {}", log.display())]
    Exit { log: std::path::PathBuf },
}

/// Why a request to the daemon failed.
#[derive(Debug, thiserror::Error)]
pub enum RequestFailure<F: std::fmt::Debug> {
    #[error("the daemon refused the request: {0:?}")]
    Refusal(F),
    #[error("the connection to the daemon closed")]
    Connection,
}

/// A connection to the daemon. Channels of a task this connection controls are opened on [`Self::transport`].
#[derive(Clone)]
pub struct DaemonClient {
    channel: Channel<Client, StreamDriver>,
    info: DaemonInfo,
}

impl DaemonClient {
    /// Gives the endpoint of the service `key`, starting it with `task` unless it runs.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn service(
        &self,
        key: &str,
        task: TaskDescription,
    ) -> Result<ServiceInfo, RequestFailure<StartFailure>> {
        Self::response(self.channel.send(&Service {
            key: key.into(),
            task,
        }))
        .await
    }

    /// Relays the channels `relays` of this connection to the running service `key`; open them on
    /// [`Self::transport`] afterwards.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal, such as no running service `key`, or a closed connection.
    pub async fn connect_service(
        &self,
        key: &str,
        relays: &[RelayChannel],
    ) -> Result<ServiceInfo, RequestFailure<ServiceConnectionFailure>> {
        Self::response(self.channel.send(&ConnectService {
            key: key.into(),
            relays: relays.to_vec().into(),
        }))
        .await
    }

    /// Stops the running service `key`; the next request for it starts it again.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal when no service `key` runs, or a closed connection.
    pub async fn stop_service(
        &self,
        key: &str,
    ) -> Result<TaskInfo, RequestFailure<ServiceStopFailure>> {
        Self::response(self.channel.send(&StopService { key: key.into() })).await
    }

    /// Connects to the daemon of `access` with the token of its token file.
    ///
    /// # Errors
    ///
    /// Returns why the daemon can't be used, [`ConnectFailure::Absent`] when nothing listens on the port.
    pub async fn connect(access: &DaemonAccess) -> Result<Self, ConnectFailure> {
        let port = access.port;

        TokenHandshake::new(access)
            .open(
                || async move {
                    TcpStream::connect(("127.0.0.1", port))
                        .await
                        .map_err(|_| ConnectFailure::Absent { port })
                },
                |stream, token| Self::open(access, stream, token),
            )
            .await
    }

    async fn open(
        access: &DaemonAccess,
        stream: TcpStream,
        token: String,
    ) -> Result<Self, ConnectFailure> {
        let port = access.port;
        let transport =
            StreamDriver::from_tcp(stream).map_err(|_| ConnectFailure::NotDaemon { port })?;
        let channel = Channel::<Client, _>::open(
            &transport,
            ChannelOptions::default(),
            &DaemonCredentials { token },
        )
        .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let info = match timeout(RESPONSE_TIMEOUT, Acknowledgement::of(&channel)).await {
            Ok(Ok(Some(info))) => info,
            Ok(Err(
                failure @ OpenFailure {
                    code: ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion,
                    ..
                },
            )) => {
                let version = DaemonHostClient::connect(access)
                    .await
                    .ok()
                    .map(|host| host.description().version.clone());

                return Err(ConnectFailure::Incompatible(Incompatibility {
                    port,
                    version,
                    failure,
                    is_update_automatic: false,
                }));
            }
            Ok(Err(OpenFailure {
                code: ErrorCode::ClosedChannel | ErrorCode::ConnectionLoss,
                ..
            })) => return Err(ConnectFailure::Shutdown { port }),
            Ok(Err(OpenFailure {
                code: ErrorCode::Denial,
                ..
            })) => {
                return Err(ConnectFailure::Denial {
                    port,
                    token_file: access.token_file.clone(),
                });
            }
            _ => return Err(ConnectFailure::NotDaemon { port }),
        };

        Ok(Self { channel, info })
    }

    /// Connects to the daemon of `access`, starting it with `command` when none runs there or the daemon there closed the
    /// connection because it stops. A daemon older than this
    /// client is updated to `command`'s version when its update is automatic.
    ///
    /// # Errors
    ///
    /// Returns why the daemon can't be used or didn't start.
    pub async fn connect_or_start(
        access: &DaemonAccess,
        command: &DaemonCommand,
    ) -> Result<Self, ConnectFailure> {
        match Self::connect(access).await {
            Err(ConnectFailure::Absent { .. } | ConnectFailure::Shutdown { .. }) => {}
            Err(ConnectFailure::Incompatible(incompatibility)) => {
                return Self::update_and_connect(access, command, incompatibility).await;
            }
            result => return result,
        }

        let log = command.start(access).await?;

        Self::connect(access)
            .await
            .map_err(|failure| match failure {
                ConnectFailure::Absent { .. } => ConnectFailure::Exit { log },
                failure => failure,
            })
    }

    /// Updates the daemon of `access` that `incompatibility` refused this client with, when it is older and
    /// `command` updates automatically, then connects to the new daemon.
    async fn update_and_connect(
        access: &DaemonAccess,
        command: &DaemonCommand,
        incompatibility: Incompatibility,
    ) -> Result<Self, ConnectFailure> {
        let is_provider_update = incompatibility
            .failure
            .version_refusal
            .as_ref()
            .is_some_and(duplex_core::VersionRefusal::is_provider_update);
        let Some(version) = command.automatic_update().filter(|_| is_provider_update) else {
            return Err(ConnectFailure::Incompatible(Incompatibility {
                is_update_automatic: command.automatic_update().is_some(),
                ..incompatibility
            }));
        };
        let host = DaemonHostClient::connect(access).await?;
        let requirement = format!("^{version}");

        host.update(Some(version), Some(&requirement), false)
            .await
            .map_err(|failure| {
                ConnectFailure::UpdateRefusal(UpdateRefusal {
                    port: access.port,
                    failure: match failure {
                        RequestFailure::Refusal(failure) => Some(failure),
                        RequestFailure::Connection => None,
                    },
                })
            })?;

        Self::connect(access).await
    }

    #[must_use]
    pub const fn info(&self) -> &DaemonInfo {
        &self.info
    }

    /// The connection's transport, for the channels of a task it controls.
    #[must_use]
    pub fn transport(&self) -> &Transport<StreamDriver> {
        self.channel.transport()
    }

    #[must_use]
    pub const fn channel(&self) -> &Channel<Client, StreamDriver> {
        &self.channel
    }

    /// Starts a task; with relays, this connection controls it.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn start(&self, start: &Start<'_>) -> Result<TaskInfo, RequestFailure<StartFailure>> {
        Self::response(self.channel.send(start)).await
    }

    /// Makes this connection control task `task`.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn attach(&self, task: u64) -> Result<TaskInfo, RequestFailure<AttachFailure>> {
        Self::response(self.channel.send(&Attach { task })).await
    }

    /// Detaches task `task` from this connection; it continues to run.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn detach(&self, task: u64) -> Result<TaskInfo, RequestFailure<TaskFailure>> {
        Self::response(self.channel.send(&Detach { task })).await
    }

    /// Ends task `task`.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn stop(&self, task: u64) -> Result<TaskInfo, RequestFailure<TaskFailure>> {
        Self::response(self.channel.send(&Stop { task })).await
    }

    /// Running tasks, then the most recent ended ones, newest first.
    ///
    /// # Errors
    ///
    /// Returns a closed connection.
    pub async fn list(
        &self,
    ) -> Result<Vec<TaskOverview>, RequestFailure<std::convert::Infallible>> {
        Self::response(self.channel.send(&List {})).await
    }

    /// Task `task` with its arguments, log and output.
    ///
    /// # Errors
    ///
    /// Returns `UnknownTask` or a closed connection.
    pub async fn describe(&self, task: u64) -> Result<TaskInfo, RequestFailure<TaskLookupFailure>> {
        Self::response(self.channel.send(&Describe { task })).await
    }

    /// Requests `TaskChange` notifications; handle them with `ClientRouter` on [`Self::channel`].
    pub fn watch(&self) {
        let _ = self.channel.send(&Watch {});
    }

    /// Lists `workspace` among the daemon's workspaces while this connection is open.
    pub fn open_workspace(&self, workspace: Workspace) {
        let _ = self.channel.send(&OpenWorkspace { workspace });
    }

    /// Workspaces of the daemon's connections.
    ///
    /// # Errors
    ///
    /// Returns a closed connection.
    pub async fn workspaces(
        &self,
    ) -> Result<Vec<Workspace>, RequestFailure<std::convert::Infallible>> {
        Self::response(self.channel.send(&Workspaces {})).await
    }

    /// The installed versions of the greybel program, newest first.
    ///
    /// # Errors
    ///
    /// Returns a closed connection.
    pub async fn toolchains(
        &self,
    ) -> Result<Vec<ToolchainInfo>, RequestFailure<std::convert::Infallible>> {
        Self::response(self.channel.send(&Toolchains {})).await
    }

    /// The path of `program` in the version of `toolchain`, which the daemon installs when no installed version fits.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal or a closed connection.
    pub async fn program_path(
        &self,
        toolchain: &ToolchainRequest,
        program: &str,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainLookupFailure>> {
        Self::response(self.channel.send(&ProgramPath {
            toolchain: toolchain.clone(),
            program: program.into(),
        }))
        .await
    }

    /// The path of `program` in the installed version of `toolchain`, without installing one.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal, `Toolchain` when no installed version fits, or a closed connection.
    pub async fn find_toolchain(
        &self,
        toolchain: &ToolchainRequest,
        program: &str,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainLookupFailure>> {
        Self::response(self.channel.send(&FindToolchain {
            toolchain: toolchain.clone(),
            program: program.into(),
        }))
        .await
    }

    /// Removes the installed `version` of the greybel program.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal, such as a version a running task uses, or a closed connection.
    pub async fn remove_toolchain(
        &self,
        version: &str,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainFailure>> {
        Self::response(self.channel.send(&RemoveToolchain {
            version: version.into(),
        }))
        .await
    }

    async fn response<T, F: std::fmt::Debug>(
        request: Result<impl Future<Output = Result<T, duplex_core::Error<F>>>, duplex_core::Error>,
    ) -> Result<T, RequestFailure<F>> {
        match request.map_err(|_| RequestFailure::Connection)?.await {
            Ok(value) => Ok(value),
            Err(duplex_core::Error::Failure(failure)) => Err(RequestFailure::Refusal(failure)),
            Err(_) => Err(RequestFailure::Connection),
        }
    }
}
