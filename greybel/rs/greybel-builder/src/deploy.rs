#[cfg(feature = "game")]
use std::cell::RefCell;

use greybel_bundler::{AssetBundle, BuildOutput, OutputFile};
#[cfg(feature = "game")]
use greybel_deploy::{DeployLine, DeployPlan, DeploySession, Progress};
#[cfg(feature = "game")]
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
#[cfg(feature = "game")]
use greyhack_message_hook_client::{Client, ClientError, ClientOptions};

#[cfg(feature = "game")]
use crate::protocol::DeployStage;
use crate::protocol::{BuildFailure, DeployProgress, DeployReport, GameSession, HookVersionNotice};

pub trait DeployObserver {
    fn handle_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn handle_progress(&self, progress: &DeployProgress<'_>);
}

impl DeployObserver for () {
    fn handle_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn handle_progress(&self, _progress: &DeployProgress<'_>) {}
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
        "Grey Hack closed the connection during the deploy: the game exited, froze, or stopped the message hook"
    )]
    Disconnect,
    #[error("Grey Hack deploy failed: {source}")]
    Hook {
        #[source]
        source: ClientError,
    },
    #[error("Grey Hack deploy failed: {0}")]
    Script(String),
}

pub(crate) struct GameDeployment<'a> {
    pub(crate) port: u16,
    /// The project folder's name, or the entry's file name without a project; the hook's installer window shows it.
    pub(crate) title: Option<String>,
    pub(crate) observer: &'a dyn DeployObserver,
}

impl GameDeployment<'_> {
    /// Each event of a running deploy script, a prompt or a progress line, arrives within this time.
    #[cfg(feature = "game")]
    const EVENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

    /// Writes `output` and `assets` into the game in one deploy session.
    #[cfg(feature = "game")]
    pub(crate) async fn deploy(
        &self,
        output: &BuildOutput,
        assets: Option<&AssetBundle>,
    ) -> Result<DeployReport, BuildFailure> {
        Self::check_sizes(output)?;

        let (port, observer) = (self.port, self.observer);
        let client = Client::connect(ClientOptions::with_port(port))
            .await
            .map_err(|source| BuildFailure::Unreachable {
                message: DeployFailure::Connect { port, source }.to_string(),
            })?;
        let result = async {
            let status = client
                .health_check()
                .await
                .map_err(|source| DeployFailure::Hook { source })?;

            if status.plugin_version != PLUGIN_VERSION {
                observer.handle_hook_version(&HookVersionNotice {
                    version: status.plugin_version.clone(),
                    target_version: PLUGIN_VERSION.into(),
                });
            }

            let plan = DeployPlan::from_output(
                output,
                assets.filter(|assets| !assets.files.is_empty()).cloned(),
            );
            let session = RefCell::new(DeploySession::new(plan));

            observer.handle_progress(&DeployProgress {
                stage: DeployStage::Allocation,
                count: 0,
                total: 0,
                path: None,
                message: None,
                report: None,
            });

            let script = session.borrow().script();
            let deployment = client
                .start_deployment(&script, self.title.as_deref())
                .await
                .map_err(|source| DeployFailure::Hook { source })?;
            let mut write_count = 0;
            let mut write_total = 0;
            let end = deployment
                .run(
                    Self::EVENT_TIMEOUT,
                    |prompt| session.borrow_mut().respond(prompt),
                    |line| {
                        for step in DeployLine::read::<Progress>(line).unwrap_or_default() {
                            match step {
                                Progress::Planned { writes } => write_total = writes,
                                Progress::Written { .. } => write_count += 1,
                                _ => {}
                            }

                            if let Some(progress) =
                                DeployProgress::from_step(step, write_count, write_total)
                            {
                                observer.handle_progress(&progress);
                            }
                        }
                    },
                )
                .await
                .map_err(|source| match source {
                    ClientError::Disconnect => DeployFailure::Disconnect,
                    source => DeployFailure::Hook { source },
                })?
                .map_err(|error| DeployFailure::Script(error.to_string()))?;

            if !end.error_message.is_empty() {
                return Err(DeployFailure::Script(end.error_message));
            }

            session
                .into_inner()
                .into_report()
                .map(|report| DeployReport::from(&report))
                .map_err(|error| DeployFailure::Script(error.to_string()))
        }
        .await;

        client.shutdown().await;

        result.map_err(|error| BuildFailure::Unreachable {
            message: error.to_string(),
        })
    }

    #[cfg(not(feature = "game"))]
    #[expect(
        clippy::unused_async,
        reason = "awaits the message hook with the feature `game`"
    )]
    pub(crate) async fn deploy(
        &self,
        output: &BuildOutput,
        _assets: Option<&AssetBundle>,
    ) -> Result<DeployReport, BuildFailure> {
        Self::check_sizes(output)?;

        let _ = (self.port, &self.title, self.observer);

        Err(BuildFailure::Unavailable)
    }

    /// Fails for a file longer than Grey Hack saves.
    fn check_sizes(output: &BuildOutput) -> Result<(), BuildFailure> {
        match output.files.iter().find_map(OutputFile::size_violation) {
            Some(message) => Err(BuildFailure::create_invalid(message)),
            None => Ok(()),
        }
    }
}

#[derive(Default)]
pub struct GameProbe {
    #[cfg(feature = "game")]
    connection: Option<(u16, Client)>,
}

impl GameProbe {
    #[cfg_attr(
        not(feature = "game"),
        expect(
            clippy::unused_async,
            reason = "awaits the message hook with the feature `game`"
        )
    )]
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

#[cfg(feature = "game")]
impl DeployProgress<'static> {
    /// None for `Planned`, whose total goes into the progress of the writes.
    fn from_step(step: Progress, write_count: u32, total: u32) -> Option<Self> {
        let progress = |stage, path: Option<String>| Self {
            stage,
            count: 0,
            total: 0,
            path: path.map(Into::into),
            message: None,
            report: None,
        };

        Some(match step {
            Progress::Planned { .. } => return None,
            Progress::Checked { unchanged, changed } => Self {
                count: unchanged,
                total: unchanged + changed,
                ..progress(DeployStage::Checked, None)
            },
            Progress::Deleted { path } => progress(DeployStage::Deleted, Some(path)),
            Progress::Written { path, .. } => Self {
                count: write_count,
                total: total.max(write_count),
                ..progress(DeployStage::Written, Some(path))
            },
            Progress::Compiling { entry } => progress(DeployStage::Compiling, Some(entry)),
            Progress::Compiled { binary } => progress(DeployStage::Compiled, Some(binary)),
            Progress::Failed { command, reason } => Self {
                message: Some(reason.into()),
                ..progress(DeployStage::Failed, Some(command))
            },
            Progress::Finished {
                written,
                unchanged,
                deleted,
                compiled,
            } => Self {
                report: Some(DeployReport {
                    written,
                    unchanged,
                    deleted,
                    compiled,
                }),
                ..progress(DeployStage::Finished, None)
            },
        })
    }
}

impl From<&greybel_deploy::DeployReport> for DeployReport {
    fn from(report: &greybel_deploy::DeployReport) -> Self {
        let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);

        Self {
            written: report.write_count,
            unchanged: report.match_count,
            deleted: count(report.deletions.len()),
            compiled: count(report.programs.len()),
        }
    }
}
