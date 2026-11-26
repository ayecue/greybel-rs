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

pub const DEFAULT_IDLE_TIMEOUT: Duration =
    Duration::from_secs(protocol::world::DEFAULT_IDLE_TIMEOUT_SECONDS as u64);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
const ENDPOINT_ARGUMENT: &str = "--world";

#[derive(Clone, Debug)]
pub struct WorldServerCommand {
    folder: PathBuf,
    program: String,
    arguments: Vec<String>,
    worlds: Option<PathBuf>,
}

impl WorldServerCommand {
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

    #[must_use]
    pub fn with_worlds(mut self, worlds: Option<PathBuf>) -> Self {
        self.worlds = worlds;

        self
    }
}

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

#[derive(Clone, Debug)]
pub struct WorldService {
    access: DaemonAccess,
    daemon: DaemonCommand,
    server: WorldServerCommand,
    idle_timeout: Duration,
}

impl WorldService {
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

    #[must_use]
    pub fn create_service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.format_service_key(seed),
            task: self.create_task_description(seed, Some(self.idle_timeout), false),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Shared,
        }
    }

    #[must_use]
    pub fn create_private_service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.format_service_key(seed),
            task: self.create_task_description(seed, None, true),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Task,
        }
    }

    pub async fn resolve_endpoint(&self, seed: &str) -> Result<String, WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        self.start(&client, seed)
            .await?
            .endpoint
            .ok_or_else(|| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: "it reported no endpoint".to_owned(),
            })
    }

    async fn start(
        &self,
        client: &DaemonClient,
        seed: &str,
    ) -> Result<ServiceInfo, WorldServiceFailure> {
        client
            .ensure_service(
                &self.format_service_key(seed),
                self.create_task_description(seed, Some(self.idle_timeout), false),
            )
            .await
            .map_err(|failure| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: failure.to_string(),
            })
    }

    #[must_use]
    pub const fn daemon(&self) -> (&DaemonAccess, &DaemonCommand) {
        (&self.access, &self.daemon)
    }

    pub async fn reset(&self, seed: &str) -> Result<(), WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        let address = self
            .start(&client, seed)
            .await?
            .endpoint
            .unwrap_or_default();

        client
            .connect_service(
                &self.format_service_key(seed),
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

        Self::await_response(&address, Acknowledgement::receive(&admin)).await?;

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

    /// The JSON array prevents seeds and folders from colliding into one key; the VS Code extension uses this key too.
    fn format_service_key(&self, seed: &str) -> String {
        let fields = match &self.server.worlds {
            Some(worlds) => vec![seed.to_owned(), worlds.display().to_string()],
            None => vec![seed.to_owned()],
        };

        format!(
            "world:{}",
            serde_json::to_string(&fields).expect("strings serialize")
        )
    }

    fn create_task_description(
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

    async fn await_response<T>(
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
