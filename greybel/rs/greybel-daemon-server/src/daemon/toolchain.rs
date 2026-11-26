use super::platform::{ToolchainInstallation, ToolchainProvider, Unavailable};
use super::{Daemon, Platform};
use crate::protocol::server::{
    StartFailure, ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest,
};

/// The daemon's requests for toolchain versions, over the platform's toolchain store.
pub(super) struct ToolchainService<'a, P: Platform> {
    daemon: &'a Daemon<P>,
}

impl<'a, P: Platform> ToolchainService<'a, P> {
    pub(super) const fn new(daemon: &'a Daemon<P>) -> Self {
        Self { daemon }
    }

    /// The installed versions; none on a platform without a toolchain store.
    pub(super) async fn list(&self) -> Vec<ToolchainInfo> {
        match self.daemon.platform.toolchains() {
            Ok(provider) => provider.list().await,
            Err(_) => Vec::new(),
        }
    }

    /// The program of `toolchain`, installed with [`ToolchainInstallation::Install`] when no installed version fits;
    /// prunes idle versions afterwards.
    pub(super) async fn program_path(
        &self,
        program: &str,
        toolchain: &ToolchainRequest,
        installation: ToolchainInstallation,
    ) -> Result<ToolchainInfo, ToolchainLookupFailure> {
        let provider =
            self.provider()
                .map_err(|unavailable| ToolchainLookupFailure::Toolchain {
                    message: unavailable.message,
                })?;
        let info = provider
            .program_path(program, toolchain, installation)
            .await?;

        provider.prune(self.versions_in_use()).await;

        Ok(info)
    }

    /// Removes the installed `version` unless a running task's program is from it or it is the daemon's own.
    pub(super) async fn remove(&self, version: &str) -> Result<ToolchainInfo, ToolchainFailure> {
        let provider = self
            .provider()
            .map_err(|unavailable| ToolchainFailure::Unavailable {
                message: unavailable.message,
            })?;

        if self
            .versions_in_use()
            .iter()
            .any(|in_use| in_use == version)
        {
            return Err(ToolchainFailure::InUse {
                version: version.to_owned(),
            });
        }

        provider.remove(version).await
    }

    /// Prunes idle versions after a task started a program of a toolchain version.
    pub(super) async fn prune(&self) {
        if let Ok(provider) = self.provider() {
            provider.prune(self.versions_in_use()).await;
        }
    }

    /// Versions of the toolchain that pruning retains: the daemon's own and the running tasks'.
    fn versions_in_use(&self) -> Vec<String> {
        let mut versions = self.daemon.tasks.toolchain_versions();

        versions.push(self.daemon.platform.connection_policy().info().version);

        versions
    }

    fn provider(&self) -> Result<&'a dyn ToolchainProvider, Unavailable> {
        self.daemon.platform.toolchains()
    }
}

impl From<ToolchainLookupFailure> for StartFailure {
    fn from(failure: ToolchainLookupFailure) -> Self {
        match failure {
            ToolchainLookupFailure::UnknownProgram {
                program,
                program_folder,
            } => Self::UnknownProgram {
                program,
                program_folder,
            },
            ToolchainLookupFailure::Toolchain { message } => Self::Toolchain { message },
        }
    }
}
