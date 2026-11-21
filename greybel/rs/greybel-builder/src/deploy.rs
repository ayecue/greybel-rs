//! Deploys build outputs and imports through Grey Hack's message-hook plugin.

use greybel_bundler::BuildOutput;
#[cfg(feature = "game")]
use greybel_bundler::Deployment;
#[cfg(feature = "game")]
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
#[cfg(feature = "game")]
use greyhack_message_hook_client::{
    BuildOutcome, BuildProgress, BuildState, Client, ClientError, ClientOptions, ScriptType,
};

#[cfg(feature = "game")]
use crate::protocol::DeployStage;
use crate::protocol::{BuildFailure, DeployProgress, GameSession, HookVersionNotice};

/// Receives what a deployment into Grey Hack reports while it runs.
pub trait DeployObserver {
    /// The message hook in the game has another version than this program targets; the deployment continues.
    fn on_hook_version(&self, notice: &HookVersionNotice<'_>);

    /// The deployment started a stage or finished a file of it.
    fn on_progress(&self, progress: &DeployProgress<'_>);
}

/// Ignores every report.
impl DeployObserver for () {
    fn on_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn on_progress(&self, _progress: &DeployProgress<'_>) {}
}

#[cfg(feature = "game")]
#[derive(Debug, thiserror::Error)]
enum DeployFailure {
    #[error("Grey Hack's message hook doesn't respond on port {port}: {source}")]
    Connect {
        port: u16,
        #[source]
        source: ClientError,
    },
    #[error(
        "Grey Hack closed the connection during the build: the game exited, froze, or stopped the message hook"
    )]
    Disconnect,
    #[error("Grey Hack build failed: {source}")]
    Build {
        #[source]
        source: ClientError,
    },
    #[error("Grey Hack build failed: {}", outcome.error_message())]
    Outcome { outcome: BuildOutcome },
}

/// A deployment of built files into the game through its message hook on `port`, which reports its progress and a
/// hook of another version to `observer`.
pub(crate) struct GameDeployment<'a> {
    pub(crate) port: u16,
    pub(crate) observer: &'a dyn DeployObserver,
}

impl GameDeployment<'_> {
    /// Deploys `output`; returns `Unavailable` without the `game` feature. A file the game can't save fails before
    /// anything is written into the game.
    pub(crate) async fn deploy(&self, output: &BuildOutput) -> Result<(), BuildFailure> {
        if let Some(message) = output
            .files
            .iter()
            .find_map(|file| GameFileLimit::violation(&file.path, &file.code))
        {
            return Err(BuildFailure::invalid(message));
        }

        #[cfg(feature = "game")]
        return self
            .deploy_through_hook(output)
            .await
            .map_err(|error| BuildFailure::Unreachable {
                message: error.to_string(),
            });

        #[cfg(not(feature = "game"))]
        {
            let _ = (self.port, self.observer);

            Err(BuildFailure::Unavailable)
        }
    }

    /// Checks the hook's version, creates a build through the message hook on `port`, uploads files and scripts,
    /// optionally compiles, and waits for completion without a time limit: the connection's health checks end it
    /// when the game exits or freezes, and the hook fails a step whose game window doesn't respond. The build is
    /// disposed afterwards, also after a failure; when this future is dropped, the closed connection makes the hook
    /// dispose it.
    #[cfg(feature = "game")]
    async fn deploy_through_hook(&self, output: &BuildOutput) -> Result<(), DeployFailure> {
        let (port, observer) = (self.port, self.observer);

        let client = Client::connect(ClientOptions::with_port(port))
            .await
            .map_err(|source| DeployFailure::Connect { port, source })?;
        let deployment = Deployment::new(output);
        let deploy_result = async {
            let status = client.health_check().await?;

            if status.plugin_version != PLUGIN_VERSION {
                observer.on_hook_version(&HookVersionNotice {
                    version: status.plugin_version.clone(),
                    target_version: PLUGIN_VERSION.into(),
                });
            }

            let build = client
                .create_build(
                    &deployment.directory,
                    &deployment.resources,
                    deployment.auto_compile,
                )
                .await?;
            let outcome = async {
                let total = u32::try_from(deployment.files.len()).unwrap_or(u32::MAX);

                observer.on_progress(&DeployProgress {
                    stage: DeployStage::Upload,
                    done: 0,
                    total,
                    path: None,
                });

                build
                    .add_resources(
                        deployment
                            .files
                            .iter()
                            .map(|file| (file.path.as_str(), file.code.as_str())),
                        UPLOADS_IN_FLIGHT,
                        |count| {
                            observer.on_progress(&DeployProgress {
                                stage: DeployStage::Upload,
                                done: count,
                                total,
                                path: None,
                            });
                        },
                    )
                    .await?;

                if let Some(script) = &deployment.post_script {
                    build.add_script(ScriptType::Post, script).await?;
                }

                let has_post_script = deployment.post_script.is_some();

                build
                    .perform_and_track(None, |progress| match DeployProgress::of_build(&progress) {
                        Some(progress) if progress.stage.should_report(has_post_script) => {
                            observer.on_progress(&progress);
                        }
                        _ => {}
                    })
                    .await
            }
            .await;
            let _ = build.dispose().await;

            outcome
        }
        .await;

        client.shutdown().await;

        match deploy_result {
            Ok(outcome) if outcome.state() == BuildState::Complete => Ok(()),
            Ok(outcome) => Err(DeployFailure::Outcome { outcome }),
            Err(ClientError::Disconnect) => Err(DeployFailure::Disconnect),
            Err(source) => Err(DeployFailure::Build { source }),
        }
    }
}

/// Requests the running game's state from the message hook over one connection, which it opens on the first check
/// and again after the hook stops responding, so a repeated check doesn't connect each time.
#[derive(Default)]
pub struct GameProbe {
    #[cfg(feature = "game")]
    connection: Option<(u16, Client)>,
}

impl GameProbe {
    /// The running game on the message hook at `port`: `Unavailable` without the `game` feature, `Unreachable` when
    /// the hook doesn't respond.
    pub async fn check(&mut self, port: u16) -> Result<GameSession, BuildFailure> {
        #[cfg(feature = "game")]
        {
            let unreachable = |source| BuildFailure::Unreachable {
                message: DeployFailure::Connect { port, source }.to_string(),
            };
            let client = match self.connection.take() {
                Some((open_port, client)) if open_port == port && client.is_connected() => client,
                previous => {
                    if let Some((_, client)) = previous {
                        client.shutdown().await;
                    }

                    Client::connect(ClientOptions {
                        connect_attempts: 1,
                        request_timeout: std::time::Duration::from_secs(3),
                        ..ClientOptions::with_port(port)
                    })
                    .await
                    .map_err(unreachable)?
                }
            };
            let status = match client.health_check().await {
                Ok(status) => status,
                Err(source) => {
                    client.shutdown().await;

                    return Err(unreachable(source));
                }
            };

            self.connection = Some((port, client));

            Ok(GameSession {
                hook_version: status.plugin_version.to_string(),
                target_hook_version: PLUGIN_VERSION.to_owned(),
                game_version: status.game_version.to_string(),
                has_player: status.has_player_client,
                is_single_player: status.is_single_player,
            })
        }

        #[cfg(not(feature = "game"))]
        {
            let _ = port;

            Err(BuildFailure::Unavailable)
        }
    }
}

/// Grey Hack's per-file character limit.
pub(crate) struct GameFileLimit;

impl GameFileLimit {
    /// Why Grey Hack can't save `code` as the file `path`: it is longer than the game's limit.
    #[must_use]
    pub(crate) fn violation(path: &str, code: &str) -> Option<String> {
        let length = code.encode_utf16().count();

        (length > BuildOutput::GAME_FILE_LIMIT).then(|| {
            format!(
                "{path} has {} characters; Grey Hack saves at most {} per file.",
                CharacterCount(length),
                CharacterCount(BuildOutput::GAME_FILE_LIMIT)
            )
        })
    }
}

/// A count written with thousands separators, as in `160,000`.
struct CharacterCount(usize);

impl std::fmt::Display for CharacterCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let digits = self.0.to_string();

        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                f.write_str(",")?;
            }

            write!(f, "{digit}")?;
        }

        Ok(())
    }
}

/// Uploads sent to the message hook before their responses arrive. Sending 250 files one response at a time took
/// 30-90 ms with the release CLI, 10-15 ms with 32 in flight.
#[cfg(feature = "game")]
const UPLOADS_IN_FLIGHT: usize = 32;

#[cfg(feature = "game")]
impl DeployProgress<'static> {
    /// The progress the message hook reports for a build stage; `None` for the states before and after the stages.
    fn of_build(progress: &BuildProgress) -> Option<Self> {
        let stage = match progress.state {
            BuildState::Allocation => DeployStage::Allocation,
            BuildState::PreScript => DeployStage::PreScript,
            BuildState::EntityCreation => DeployStage::FileCreation,
            BuildState::PostScript => DeployStage::PostScript,
            BuildState::Cleanup => DeployStage::Cleanup,
            _ => return None,
        };

        Some(Self {
            stage,
            done: progress.done,
            total: progress.total,
            path: (!progress.location.is_empty()).then(|| progress.location.clone().into()),
        })
    }
}

#[cfg(feature = "game")]
impl DeployStage {
    /// Whether a deployment reports this stage: the message hook passes through its script stages also without a
    /// script, and a deployment has no pre-build script and a post-build script only when it compiles.
    fn should_report(self, has_post_script: bool) -> bool {
        match self {
            Self::PreScript => false,
            Self::PostScript => has_post_script,
            _ => true,
        }
    }
}
