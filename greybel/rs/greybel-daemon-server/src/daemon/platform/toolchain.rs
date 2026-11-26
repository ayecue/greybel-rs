use futures_util::future::LocalBoxFuture;

use crate::protocol::server::{
    ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest,
};

/// The installed versions of the toolchain, which tasks start programs from.
pub trait ToolchainProvider {
    /// The installed versions.
    fn list(&self) -> LocalBoxFuture<'_, Vec<ToolchainInfo>>;

    /// The path of `program` in a version of `toolchain`, installed with [`ToolchainInstallation::Install`] when no
    /// installed version fits.
    fn program_path<'a>(
        &'a self,
        program: &'a str,
        toolchain: &'a ToolchainRequest,
        installation: ToolchainInstallation,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainLookupFailure>>;

    /// Removes the installed `version`.
    fn remove<'a>(
        &'a self,
        version: &'a str,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainFailure>>;

    /// Removes the versions that are unused for a while and not in `versions_in_use`.
    fn prune(&self, versions_in_use: Vec<String>) -> LocalBoxFuture<'_, ()>;
}

/// Whether a request for a toolchain's program installs a version when none fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolchainInstallation {
    /// Installs the requested version when no installed version fits.
    Install,
    /// Only looks up installed versions.
    Lookup,
}
