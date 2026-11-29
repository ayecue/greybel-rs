mod protocol;

use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use duplex_core::{Channel, ChannelOptions, ErrorCode, Protocol};
use greybel_daemon_client::{
    Acknowledgement, ConnectFailure, DaemonClient, DaemonCommand, OpenFailure,
};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, RelayChannel, ServiceInfo, ServiceScope, ServiceUse, Start, Stdio,
    TaskDescription, TaskEnd, TaskInfo,
};
use greyhack_world_host::WorldListEntry;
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
    #[error(
        "the world server of seed \"{seed}\" is running; stop it before deleting the saved world"
    )]
    WorldServerActive { seed: String },
    #[error("the world administration task failed: {message}")]
    Administration { message: String },
}

#[derive(Clone, Copy, Debug)]
pub struct WorldSize {
    bytes: u64,
}

impl WorldSize {
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self { bytes }
    }
}

impl fmt::Display for WorldSize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];

        if self.bytes < 1024 {
            return write!(formatter, "{} B", self.bytes);
        }

        let mut value = self.bytes;
        let mut remainder = 0;
        let mut unit = 0;

        while value >= 1024 && unit < UNITS.len() - 1 {
            remainder = value % 1024;
            value /= 1024;
            unit += 1;
        }

        let mut tenths = (remainder * 10 + 512) / 1024;

        if tenths == 10 {
            value += 1;
            tenths = 0;
        }

        if tenths == 0 {
            write!(formatter, "{value} {}", UNITS[unit])
        } else {
            write!(formatter, "{value}.{tenths} {}", UNITS[unit])
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorldDescription {
    pub entry: WorldListEntry,
    pub is_running: bool,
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

    pub async fn list(&self) -> Result<Vec<WorldDescription>, WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;
        let tasks = client
            .list()
            .await
            .map_err(|failure| WorldServiceFailure::Administration {
                message: failure.to_string(),
            })?;
        let output = self
            .run_admin(&client, &["worlds", "list", "--json"])
            .await?;
        let entries = WorldListEntry::read_json(output.trim()).map_err(|error| {
            WorldServiceFailure::Administration {
                message: error.to_string(),
            }
        })?;

        Ok(entries
            .into_iter()
            .map(|entry| {
                let key = self.format_service_key(&entry.seed);
                let is_running = tasks
                    .iter()
                    .any(|task| task.service.as_deref() == Some(&key) && task.end.is_none());

                WorldDescription { entry, is_running }
            })
            .collect())
    }

    pub async fn delete(&self, seed: &str, stop: bool) -> Result<(), WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;
        let key = self.format_service_key(seed);
        let tasks = client
            .list()
            .await
            .map_err(|failure| WorldServiceFailure::Administration {
                message: failure.to_string(),
            })?;
        let is_running = tasks
            .iter()
            .any(|task| task.service.as_deref() == Some(&key) && task.end.is_none());

        if is_running && !stop {
            return Err(WorldServiceFailure::WorldServerActive {
                seed: seed.to_owned(),
            });
        }

        if is_running {
            client.stop_service(&key).await.map_err(|failure| {
                WorldServiceFailure::Administration {
                    message: failure.to_string(),
                }
            })?;
        }

        self.run_admin(&client, &["worlds", "delete", "--seed", seed])
            .await?;

        Ok(())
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

    async fn run_admin(
        &self,
        client: &DaemonClient,
        arguments: &[&str],
    ) -> Result<String, WorldServiceFailure> {
        let mut task_arguments = self.server.arguments.clone();

        task_arguments.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        if let Some(worlds) = &self.server.worlds {
            task_arguments.extend(["--worlds".to_owned(), worlds.display().to_string()]);
        }

        let start = Instant::now();
        let task = client
            .start(&Start {
                task: TaskDescription {
                    program: self.server.program.clone(),
                    arguments: task_arguments,
                    folder: None,
                    toolchain: None,
                    program_folder: Some(self.server.folder.display().to_string()),
                    kind: "world-admin".to_owned(),
                    title: "Saved world administration".to_owned(),
                    group: None,
                    stdio: Stdio::Text,
                    detached: false,
                },
                services: Vec::new().into(),
                relays: Vec::new().into(),
            })
            .await
            .map_err(|failure| WorldServiceFailure::Administration {
                message: failure.to_string(),
            })?;

        loop {
            let info = client.describe(task.id).await.map_err(|failure| {
                WorldServiceFailure::Administration {
                    message: failure.to_string(),
                }
            })?;

            if info.end.is_some() {
                return Self::read_admin_output(info);
            }

            if start.elapsed() >= RESPONSE_TIMEOUT {
                let _ = client.stop(task.id).await;

                return Err(WorldServiceFailure::Administration {
                    message: "the task did not end within 60 seconds".to_owned(),
                });
            }

            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn read_admin_output(info: TaskInfo) -> Result<String, WorldServiceFailure> {
        match info.end {
            Some(TaskEnd::Exit { code: Some(0) }) => Ok(info.output.unwrap_or_default()),
            Some(TaskEnd::Exit { code }) => Err(WorldServiceFailure::Administration {
                message: format!("exit code {}; {}", code.unwrap_or(-1), info.log.join("\n")),
            }),
            Some(TaskEnd::Termination { reason }) => {
                Err(WorldServiceFailure::Administration { message: reason })
            }
            Some(TaskEnd::Failure { message }) => {
                Err(WorldServiceFailure::Administration { message })
            }
            None => Err(WorldServiceFailure::Administration {
                message: "the task has no exit report".to_owned(),
            }),
        }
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
