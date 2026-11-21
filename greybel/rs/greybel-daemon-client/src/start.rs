use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use greybel_daemon_server::{DaemonAccess, DaemonProcess};

use crate::ConnectFailure;

/// How a client starts the daemon when none runs, and whether it updates an older one.
#[derive(Clone, Debug)]
pub struct DaemonCommand {
    process: DaemonProcess,
    /// The client's version of greybel, which an older daemon is updated to without a prompt.
    automatic_update: Option<String>,
}

impl DaemonCommand {
    /// The daemon started as `program` with `arguments`, stopping after `idle_timeout` without use; zero never stops.
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        arguments: impl IntoIterator<Item = impl Into<OsString>>,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            process: DaemonProcess::new(program, arguments, idle_timeout),
            automatic_update: None,
        }
    }

    /// Updates a daemon older than this client to the newest release compatible with `version`, the client's
    /// version of greybel, when the client connects to it; without, the connection fails and suggests
    /// `greybel daemon update`.
    #[must_use]
    pub fn with_automatic_update(mut self, version: impl Into<String>) -> Self {
        self.automatic_update = Some(version.into());

        self
    }

    pub(crate) fn automatic_update(&self) -> Option<&str> {
        self.automatic_update.as_deref()
    }

    /// Starts the daemon of `access` and waits until it listens or exits. Returns its log file.
    pub(crate) async fn start(&self, access: &DaemonAccess) -> Result<PathBuf, ConnectFailure> {
        self.process
            .start(access)
            .await
            .map(|launch| launch.log)
            .map_err(|source| ConnectFailure::Spawn { source })
    }
}
