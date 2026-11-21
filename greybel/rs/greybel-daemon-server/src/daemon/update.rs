use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use duplex_core::Protocol;
use futures_util::future::select;
use scheduler::Clock as _;

use super::{Daemon, Platform};
use crate::protocol::host::{DaemonDescription, UpdateFailure, UpdateResult};
use crate::protocol::server::Daemon as DaemonProtocol;

/// The daemon-host requests that describe and replace the daemon.
pub(super) struct UpdateService<'a, P: Platform> {
    daemon: &'a Rc<Daemon<P>>,
}

impl<'a, P: Platform> UpdateService<'a, P> {
    /// Time an updated daemon waits for its client to close the connection the update's response went over.
    const RESPONSE_TIME: Duration = Duration::from_secs(2);

    pub(super) const fn new(daemon: &'a Rc<Daemon<P>>) -> Self {
        Self { daemon }
    }

    /// The description a daemon-host client gets when it connects.
    pub(super) fn describe(&self) -> DaemonDescription {
        let info = self.daemon.platform.connection_policy().info();

        DaemonDescription {
            version: info.version,
            pid: info.pid,
            daemon_majors: vec![<DaemonProtocol as Protocol>::VERSION.major],
            tasks: self.daemon.tasks.active_programs(),
        }
    }

    /// Replaces the daemon with the daemon of the version that `version` and `requirement` select, as `Update` of
    /// the daemon-host protocol describes; with `force`, stops running tasks first, else refuses while they run.
    pub(super) async fn update(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
        force: bool,
    ) -> Result<UpdateResult, UpdateFailure> {
        let replacement = self.daemon.platform.replacement().map_err(|unavailable| {
            UpdateFailure::Unavailable {
                message: unavailable.message,
            }
        })?;

        self.check_idle(force)?;

        let target = replacement.resolve(version, requirement).await?;
        let info = self.daemon.platform.connection_policy().info();

        if target.version == info.version {
            return Ok(UpdateResult {
                version: info.version,
                pid: info.pid,
                is_replacement: false,
            });
        }

        self.check_idle(force)?;

        for id in self.daemon.tasks.active_ids() {
            let _ = self
                .daemon
                .tasks
                .stop(self.daemon, id, "the daemon was updated");
        }

        let _ = self.daemon.tasks.all_ends().await;
        let pid = replacement.replace(&target).await?;

        Ok(UpdateResult {
            version: target.version,
            pid,
            is_replacement: true,
        })
    }

    /// Stops the daemon once the client of connection `connection` closed it, after it got the update's response, or
    /// after [`Self::RESPONSE_TIME`].
    pub(super) async fn stop_after_response(&self, connection: u64) {
        let close = self.daemon.connections.host_close_event(connection);
        let sleep = self.daemon.platform.scheduler().sleep(Self::RESPONSE_TIME);

        if let Some(close) = close {
            let _ = select(pin!(close), pin!(sleep)).await;
        }

        self.daemon.request_shutdown();
    }

    /// Refuses an update while tasks other than services run, unless `force`.
    fn check_idle(&self, force: bool) -> Result<(), UpdateFailure> {
        let tasks = self.daemon.tasks.active_programs();

        if tasks.is_empty() || force {
            Ok(())
        } else {
            Err(UpdateFailure::Busy { tasks })
        }
    }
}
