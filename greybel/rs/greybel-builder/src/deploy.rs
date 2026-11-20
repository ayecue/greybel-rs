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
use crate::protocol::{BuildFailure, DeployProgress, HookVersionNotice};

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

/// Deploys `output` through the message hook on `port`; returns `Unavailable` without the `game` feature. A file the
/// game can't save fails before anything is written into the game. Progress and a hook of another version are passed
/// to `observer`.
pub(crate) async fn deploy(
    port: u16,
    output: &BuildOutput,
    observer: &dyn DeployObserver,
) -> Result<(), BuildFailure> {
    if let Some(message) = output
        .files
        .iter()
        .find_map(|file| GameFileLimit::violation(&file.path, &file.code))
    {
        return Err(BuildFailure::invalid(message));
    }

    #[cfg(feature = "game")]
    return output
        .deploy(port, observer)
        .await
        .map_err(|error| BuildFailure::Unreachable {
            message: error.to_string(),
        });

    #[cfg(not(feature = "game"))]
    {
        let _ = (port, output, observer);

        Err(BuildFailure::Unavailable)
    }
}

/// Grey Hack's per-file character limit.
pub struct GameFileLimit;

impl GameFileLimit {
    /// Why Grey Hack can't save `code` as the file `path`: it is longer than the game's limit.
    #[must_use]
    pub fn violation(path: &str, code: &str) -> Option<String> {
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

/// Deploys a `BuildOutput` through Grey Hack's message hook.
#[cfg(feature = "game")]
trait GameDeployment {
    /// Checks the hook's version, creates a build through the message hook on `port`, uploads files and scripts,
    /// optionally compiles, and waits for completion without a time limit: the connection's health checks end it
    /// when the game exits or freezes, and the hook fails a step whose game window doesn't respond. The build is
    /// disposed afterwards, also after a failure; when this future is dropped, the closed connection makes the hook
    /// dispose it.
    async fn deploy(&self, port: u16, observer: &dyn DeployObserver) -> Result<(), DeployFailure>;
}

#[cfg(feature = "game")]
impl GameDeployment for BuildOutput {
    async fn deploy(&self, port: u16, observer: &dyn DeployObserver) -> Result<(), DeployFailure> {
        let client = Client::connect(ClientOptions::with_port(port))
            .await
            .map_err(|source| DeployFailure::Connect { port, source })?;
        let deployment = Deployment::new(self);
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
                build
                    .add_script(ScriptType::Pre, &deployment.pre_script)
                    .await?;

                let total = u32::try_from(deployment.files.len()).unwrap_or(u32::MAX);

                observer.on_progress(&DeployProgress {
                    stage: DeployStage::Upload,
                    done: 0,
                    total,
                    path: None,
                });

                for (count, file) in (1..).zip(&deployment.files) {
                    build.add_resource(&file.path, &file.code).await?;
                    observer.on_progress(&DeployProgress {
                        stage: DeployStage::Upload,
                        done: count,
                        total,
                        path: None,
                    });
                }

                if let Some(script) = &deployment.post_script {
                    build.add_script(ScriptType::Post, script).await?;
                }

                let has_post_script = deployment.post_script.is_some();

                build
                    .perform_and_track(None, |progress| match DeployProgress::of_build(&progress) {
                        Some(progress)
                            if has_post_script || progress.stage != DeployStage::PostScript =>
                        {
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
