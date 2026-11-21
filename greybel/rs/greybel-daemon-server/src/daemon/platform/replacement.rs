use std::path::PathBuf;

use futures_util::future::LocalBoxFuture;

use crate::protocol::host::UpdateFailure;

/// Replaces the running daemon by the daemon of another version.
pub trait DaemonReplacement {
    /// The daemon program of the version an update installs: the newest release that meets `requirement`, else
    /// `version`, else the newest release; installs it when needed.
    fn resolve<'a>(
        &'a self,
        version: Option<&'a str>,
        requirement: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<UpdateTarget, UpdateFailure>>;

    /// Releases the daemon's port to the daemon program of `target`, started with this daemon's settings, and returns
    /// its process id once it listens; on a failure this daemon listens again.
    fn replace<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> LocalBoxFuture<'a, Result<u32, UpdateFailure>>;
}

/// The daemon an update replaces the running one with.
#[derive(Debug, Clone)]
pub struct UpdateTarget {
    /// Version of greybel the daemon is from.
    pub version: String,
    /// The `greybel-daemon` program of that version.
    pub program: PathBuf,
}
