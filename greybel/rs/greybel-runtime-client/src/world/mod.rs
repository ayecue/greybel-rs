//! The world servers runtimes run their programs in: the world server of a seed that the programs of this machine
//! share, a service of the machine's daemon, which starts it for the first task or request that uses it, or a world
//! server of one runtime alone. A server stops after its idle time without connections.

mod protocol;

use std::path::PathBuf;
use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, ErrorCode, Protocol};
use greybel_daemon_client::{
    Acknowledgement, ConnectFailure, DaemonClient, DaemonCommand, OpenFailure,
};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, RelayChannel, ServiceInfo, ServiceScope, ServiceUse, Stdio, TaskDescription,
};
use protocol::admin::{Admin, Reset, ResetFailure, WorldHost};
use protocol::world::World;
use tokio::time::timeout;

/// Idle time without connections before a world server stops: the world protocol's `DEFAULT_IDLE_TIMEOUT_SECONDS`.
pub const DEFAULT_IDLE_TIMEOUT: Duration =
    Duration::from_secs(protocol::world::DEFAULT_IDLE_TIMEOUT_SECONDS as u64);
/// Time a world server has to respond.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
/// Argument a runtime takes the endpoint of its world server with.
const ENDPOINT_ARGUMENT: &str = "--world";

/// The world server program the daemon starts for a seed: a program of `folder` with leading arguments; `--port`,
/// `--seed`, `--idle-timeout` and `--worlds` follow them.
#[derive(Clone, Debug)]
pub struct WorldServerCommand {
    folder: PathBuf,
    program: String,
    arguments: Vec<String>,
    worlds: Option<PathBuf>,
}

impl WorldServerCommand {
    /// The program file `program`, such as `greybel` or `greyhack-world-server`, with `arguments`.
    ///
    /// # Panics
    ///
    /// Panics when `program` names no file of a folder.
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        arguments: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let program = program.into();
        let name = program
            .file_stem()
            .expect("the program names a file")
            .to_string_lossy()
            .into_owned();

        Self {
            folder: program.parent().map(PathBuf::from).unwrap_or_default(),
            program: name,
            arguments: arguments.into_iter().map(Into::into).collect(),
            worlds: None,
        }
    }

    /// Saves the worlds in `worlds` instead of `greybel/worlds` of the data folder.
    #[must_use]
    pub fn with_worlds(mut self, worlds: Option<PathBuf>) -> Self {
        self.worlds = worlds;

        self
    }
}

/// Reason the machine's world server of a seed can't be used or reset.
#[derive(Debug, thiserror::Error)]
pub enum WorldServiceFailure {
    #[error("the daemon can't be used: {0}")]
    Daemon(#[from] ConnectFailure),
    #[error("the world server of seed \"{seed}\" couldn't start: {message}")]
    Start { seed: String, message: String },
    #[error("the world server at {address} runs seed \"{seed}\"")]
    Seed { address: String, seed: String },
    #[error("the world server at {address}: {failure}")]
    Incompatible {
        address: String,
        failure: OpenFailure,
    },
    #[error("the world server at {address} doesn't respond")]
    Unresponsive { address: String },
    #[error(
        "the world server of seed \"{seed}\" stores its world in a database, which a reset would overwrite"
    )]
    Persistent { seed: String },
}

/// The world servers of the machine's daemon, one per seed.
#[derive(Clone, Debug)]
pub struct WorldService {
    access: DaemonAccess,
    daemon: DaemonCommand,
    server: WorldServerCommand,
    idle_timeout: Duration,
}

impl WorldService {
    /// World servers of the daemon of `access`, started by `daemon` when none runs, that start a seed's server with
    /// `server`; a started server stops after `idle_timeout` without connections, zero never stops it.
    #[must_use]
    pub const fn new(
        access: DaemonAccess,
        daemon: DaemonCommand,
        server: WorldServerCommand,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            access,
            daemon,
            server,
            idle_timeout,
        }
    }

    /// The service of the world server of `seed` for a task whose program connects to it with `--world`.
    #[must_use]
    pub fn service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.service_key(seed),
            task: self.task_description(seed, Some(self.idle_timeout), false),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Shared,
        }
    }

    /// A world server of `seed` in memory for one task alone, which the daemon stops when the task ends.
    #[must_use]
    pub fn private_service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.service_key(seed),
            task: self.task_description(seed, None, true),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Task,
        }
    }

    /// The endpoint of the world server of `seed`, which the daemon starts unless it runs.
    ///
    /// # Errors
    ///
    /// Returns why the daemon or the world server can't be used.
    pub async fn endpoint(&self, seed: &str) -> Result<String, WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        self.start(&client, seed)
            .await?
            .endpoint
            .ok_or_else(|| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: "it reported no endpoint".to_owned(),
            })
    }

    /// The world server of `seed`, which the daemon starts unless it runs.
    async fn start(
        &self,
        client: &DaemonClient,
        seed: &str,
    ) -> Result<ServiceInfo, WorldServiceFailure> {
        client
            .service(
                &self.service_key(seed),
                self.task_description(seed, Some(self.idle_timeout), false),
            )
            .await
            .map_err(|failure| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: failure.to_string(),
            })
    }

    /// The daemon of the world servers, and the command that starts it.
    #[must_use]
    pub const fn daemon(&self) -> (&DaemonAccess, &DaemonCommand) {
        (&self.access, &self.daemon)
    }

    /// Regenerates the world of `seed`, interrupting its programs.
    ///
    /// # Errors
    ///
    /// Returns why the world server can't be reset: it can't be used, or its world is stored in a database.
    pub async fn reset(&self, seed: &str) -> Result<(), WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        let address = self
            .start(&client, seed)
            .await?
            .endpoint
            .unwrap_or_default();

        client
            .connect_service(
                &self.service_key(seed),
                &[RelayChannel {
                    channel: <WorldHost as Protocol>::CHANNEL_ID,
                    program_role: ChannelRole::Provider,
                }],
            )
            .await
            .map_err(|failure| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: failure.to_string(),
            })?;

        let admin = Channel::<Admin, _>::new(client.transport(), ChannelOptions::default());

        Self::response(&address, Acknowledgement::of(&admin)).await?;

        let reset = admin
            .send(&Reset {})
            .map_err(|_| WorldServiceFailure::Unresponsive {
                address: address.clone(),
            })?;

        match reset.await {
            Ok(_) => Ok(()),
            Err(duplex_core::Error::Failure(ResetFailure::Persistent)) => {
                Err(WorldServiceFailure::Persistent {
                    seed: seed.to_owned(),
                })
            }
            Err(_) => Err(WorldServiceFailure::Unresponsive { address }),
        }
    }

    /// The daemon's service key of the world server of `seed`: `world:` and the JSON array of the seed, with the worlds
    /// folder when it isn't the default one, so a server saving elsewhere isn't shared and no seed or folder text can
    /// produce another's key. Every client uses this key: the VS Code extension too.
    fn service_key(&self, seed: &str) -> String {
        let fields = match &self.server.worlds {
            Some(worlds) => vec![seed.to_owned(), worlds.display().to_string()],
            None => vec![seed.to_owned()],
        };

        format!(
            "world:{}",
            serde_json::to_string(&fields).expect("strings serialize")
        )
    }

    /// The world server task of `seed` that stops after `idle_timeout` without connections, or never, storing its
    /// world in memory for `is_private`.
    fn task_description(
        &self,
        seed: &str,
        idle_timeout: Option<Duration>,
        is_private: bool,
    ) -> TaskDescription {
        let mut arguments = self.server.arguments.clone();

        arguments.extend([
            "--port".to_owned(),
            "0".to_owned(),
            "--seed".to_owned(),
            seed.to_owned(),
            "--idle-timeout".to_owned(),
            idle_timeout
                .map_or(0, |timeout| timeout.as_secs())
                .to_string(),
        ]);

        if is_private {
            arguments.push("--memory".to_owned());
        } else if let Some(worlds) = &self.server.worlds {
            arguments.extend(["--worlds".to_owned(), worlds.display().to_string()]);
        }

        TaskDescription {
            program: self.server.program.clone(),
            arguments,
            folder: None,
            toolchain: None,
            program_folder: Some(self.server.folder.display().to_string()),
            kind: "world".to_owned(),
            title: if is_private {
                format!("Own world of seed \"{seed}\"")
            } else {
                format!("World of seed \"{seed}\"")
            },
            group: None,
            stdio: Stdio::Protocol,
            detached: true,
        }
    }

    /// Waits for `handshake` within [`RESPONSE_TIMEOUT`] and classifies its failure.
    async fn response<T>(
        address: &str,
        handshake: impl Future<Output = Result<T, OpenFailure>>,
    ) -> Result<T, WorldServiceFailure> {
        match timeout(RESPONSE_TIMEOUT, handshake).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(
                failure @ OpenFailure {
                    code: ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion,
                    ..
                },
            )) => Err(WorldServiceFailure::Incompatible {
                address: address.to_owned(),
                failure,
            }),
            Ok(Err(_)) | Err(_) => Err(WorldServiceFailure::Unresponsive {
                address: address.to_owned(),
            }),
        }
    }
}
