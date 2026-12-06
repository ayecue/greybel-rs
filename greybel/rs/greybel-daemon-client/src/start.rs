use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use greybel_daemon_server::{DaemonAccess, DaemonLaunch, DaemonProcess};

use crate::ConnectFailure;

#[derive(Clone, Debug)]
pub struct DaemonCommand {
    process: DaemonProcess,
    automatic_update: Option<String>,
}

impl DaemonCommand {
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

    #[must_use]
    pub fn with_automatic_update(mut self, version: impl Into<String>) -> Self {
        self.automatic_update = Some(version.into());

        self
    }

    pub(crate) fn automatic_update(&self) -> Option<&str> {
        self.automatic_update.as_deref()
    }

    pub(crate) async fn start(
        &self,
        access: &DaemonAccess,
    ) -> Result<DaemonLaunch, ConnectFailure> {
        self.process
            .start(access)
            .await
            .map_err(|source| ConnectFailure::Spawn { source })
    }
}
