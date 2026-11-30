use greybel_bundler::{AssetBundle, BuildOutput, OutputFile};
#[cfg(feature = "game")]
use greybel_bundler::{AssetRecord, Deployment};
use greybel_documents::Uri;
#[cfg(feature = "game")]
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
#[cfg(feature = "game")]
use greyhack_message_hook_client::{
    BuildOutcome, BuildProgress, BuildState, Client, ClientError, ClientOptions, ScriptType,
};

#[cfg(feature = "game")]
use crate::protocol::DeployStage;
use crate::protocol::{BuildFailure, DeployProgress, GameSession, HookVersionNotice};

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

pub(crate) struct GameDeployment<'a> {
    pub(crate) port: u16,
    pub(crate) observer: &'a dyn DeployObserver,
}

impl GameDeployment<'_> {
    #[cfg_attr(
        not(feature = "game"),
        expect(
            clippy::unused_async,
            reason = "awaits the message hook with the feature `game`"
        )
    )]
    pub(crate) async fn deploy(&self, output: &BuildOutput) -> Result<(), BuildFailure> {
        if let Some(message) = output.files.iter().find_map(OutputFile::size_violation) {
            return Err(BuildFailure::create_invalid(message));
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

    /// Writes the assets whose content the asset folder's record lists differently, deletes those the project no
    /// longer has, and writes the new record.
    #[cfg_attr(
        not(feature = "game"),
        expect(
            clippy::unused_async,
            reason = "awaits the message hook with the feature `game`"
        )
    )]
    pub(crate) async fn deploy_assets(
        &self,
        assets: &AssetBundle,
        root: &Uri,
    ) -> Result<(), BuildFailure> {
        #[cfg(feature = "game")]
        {
            let unreachable = |error: DeployFailure| BuildFailure::Unreachable {
                message: error.to_string(),
            };
            let port = self.port;
            let client = Client::connect(ClientOptions::with_port(port))
                .await
                .map_err(|source| unreachable(DeployFailure::Connect { port, source }))?;
            let previous = client
                .read_file(&assets.record_path())
                .await
                .ok()
                .flatten()
                .and_then(|text| AssetRecord::parse(&text));
            let upload = assets.plan_upload(previous.as_ref());
            let result = if upload.is_record_current {
                Ok(())
            } else {
                self.deploy(&assets.to_output(root, &upload)).await
            };
            let mut deletion = Ok(());

            for path in upload.deletions.iter().filter(|_| result.is_ok()) {
                if let Err(source) = client
                    .delete_file(&format!("{}/{path}", assets.ingame_folder))
                    .await
                {
                    deletion = Err(unreachable(DeployFailure::Build { source }));

                    break;
                }
            }

            client.shutdown().await;

            result.and(deletion)
        }

        #[cfg(not(feature = "game"))]
        {
            let _ = (assets, root);

            Err(BuildFailure::Unavailable)
        }
    }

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
                observer.handle_hook_version(&HookVersionNotice {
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

                observer.handle_progress(&DeployProgress {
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
                            observer.handle_progress(&DeployProgress {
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
                    .perform_and_track(None, |progress| {
                        match DeployProgress::from_build_progress(&progress) {
                            Some(progress) if progress.stage.should_report(has_post_script) => {
                                observer.handle_progress(&progress);
                            }
                            _ => {}
                        }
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

/// 250 files took 30-90 ms one response at a time, 10-15 ms with 32 in flight.
#[cfg(feature = "game")]
const UPLOADS_IN_FLIGHT: usize = 32;

#[cfg(feature = "game")]
impl DeployProgress<'static> {
    fn from_build_progress(progress: &BuildProgress) -> Option<Self> {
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
    fn should_report(self, has_post_script: bool) -> bool {
        match self {
            Self::PreScript => false,
            Self::PostScript => has_post_script,
            _ => true,
        }
    }
}
