use duplex_core::Protocol;
use greybel_daemon_client::{ConnectFailure, DaemonHostClient, RequestFailure, UpdateRefusal};
use greybel_daemon_server::protocol::admin::{DaemonDescription, UpdateFailure, UpdateResult};
use greybel_daemon_server::protocol::client::Daemon;
use greybel_daemon_server::{DaemonAccess, DaemonRun};
use greybel_toolchain::{ReleaseVersion, ToolchainName};

use crate::error::DoctorError;
use crate::report::{Check, CheckId, CheckState, Fix};
use crate::runtime::LocalRuntime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPolicy {
    Retain,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonState {
    Absent,
    Responsive(DaemonDescription),
    /// The process has the daemon's run lock but doesn't accept connections on the port.
    ClosedPort {
        pid: u32,
    },
    /// The process has the daemon's run lock but doesn't respond to the daemon-host protocol.
    Stuck {
        pid: u32,
    },
}

/// Every daemon version implements this daemon-host protocol.
pub trait DaemonHost: Send + Sync {
    fn port(&self) -> u16;

    fn describe(&self) -> Result<DaemonState, String>;

    fn update(&self, version: &str, tasks: TaskPolicy) -> Result<UpdateResult, DoctorError>;

    /// Kills process `pid` only while it has the daemon's run lock.
    fn stop(&self, pid: u32) -> Result<(), DoctorError>;
}

pub struct LocalDaemonHost {
    access: DaemonAccess,
}

impl LocalDaemonHost {
    #[must_use]
    pub const fn new(access: DaemonAccess) -> Self {
        Self { access }
    }
}

impl DaemonHost for LocalDaemonHost {
    fn port(&self) -> u16 {
        self.access.port
    }

    fn describe(&self) -> Result<DaemonState, String> {
        LocalRuntime::block_on(async {
            match DaemonHostClient::connect(&self.access).await {
                Ok(host) => Ok(DaemonState::Responsive(host.description().clone())),
                Err(ConnectFailure::Absent { .. }) => Ok(DaemonState::Absent),
                Err(ConnectFailure::ClosedPort { pid, .. }) => Ok(DaemonState::ClosedPort { pid }),
                Err(ConnectFailure::Stuck { pid, .. }) => Ok(DaemonState::Stuck { pid }),
                Err(failure) => Err(failure.to_string()),
            }
        })
    }

    fn stop(&self, pid: u32) -> Result<(), DoctorError> {
        let port = self.access.port;

        match DaemonRun::kill(&self.access.run_lock(), pid) {
            Ok(true) => Ok(()),
            Ok(false) => Err(DoctorError::Daemon(format!(
                "greybel-daemon (PID {pid}) no longer runs on port {port}."
            ))),
            Err(error) => Err(DoctorError::Daemon(format!(
                "greybel-daemon (PID {pid}) can't be stopped: {error}"
            ))),
        }
    }

    fn update(&self, version: &str, tasks: TaskPolicy) -> Result<UpdateResult, DoctorError> {
        let port = self.access.port;

        LocalRuntime::block_on(async {
            let host = DaemonHostClient::connect(&self.access)
                .await
                .map_err(|failure| DoctorError::Daemon(failure.to_string()))?;

            host.update(Some(version), None, tasks == TaskPolicy::Stop)
                .await
                .map_err(|failure| {
                    let failure = match failure {
                        RequestFailure::Refusal(failure) => Some(failure),
                        RequestFailure::Connection => None,
                    };
                    let is_busy = matches!(failure, Some(UpdateFailure::Busy { .. }));
                    let message = UpdateRefusal { port, failure }.to_string();

                    if is_busy {
                        DoctorError::DaemonBusy(message)
                    } else {
                        DoctorError::Daemon(message)
                    }
                })
        })
    }
}

pub struct DaemonCheck<'a> {
    host: &'a dyn DaemonHost,
}

impl<'a> DaemonCheck<'a> {
    const TITLE: &'static str = "Daemon";
    const VERSION_TITLE: &'static str = "Daemon version";

    pub const fn new(host: &'a dyn DaemonHost) -> Self {
        Self { host }
    }

    pub fn check(&self, version: Option<&str>) -> Vec<Check> {
        let port = self.host.port();
        let description = match self.host.describe() {
            Ok(DaemonState::Responsive(description)) => description,
            Ok(DaemonState::Absent) => {
                return vec![Check::new(
                    CheckId::Daemon,
                    CheckState::Ok,
                    Self::TITLE,
                    format!(
                        "No daemon runs on port {port}; commands and editors start one when they need it."
                    ),
                )];
            }
            Ok(DaemonState::ClosedPort { pid }) => {
                return vec![
                    Check::new(
                        CheckId::Daemon,
                        CheckState::Problem,
                        Self::TITLE,
                        format!(
                            "greybel-daemon (PID {pid}) runs but doesn't accept connections on port {port}."
                        ),
                    )
                    .with_fix(Fix::StopDaemon { pid }),
                ];
            }
            Ok(DaemonState::Stuck { pid }) => {
                return vec![
                    Check::new(
                        CheckId::Daemon,
                        CheckState::Problem,
                        Self::TITLE,
                        format!("greybel-daemon (PID {pid}) on port {port} stopped responding."),
                    )
                    .with_fix(Fix::StopDaemon { pid }),
                ];
            }
            Err(failure) => {
                return vec![Check::new(
                    CheckId::Daemon,
                    CheckState::Problem,
                    Self::TITLE,
                    failure,
                )];
            }
        };
        let mut checks = vec![Check::new(
            CheckId::Daemon,
            CheckState::Ok,
            Self::TITLE,
            format!(
                "The daemon of greybel {} runs on port {port} (process {}).",
                description.version, description.pid
            ),
        )];

        if let Some(version) = version {
            checks.push(Self::check_version(&description, version));
        }

        checks
    }

    fn check_version(description: &DaemonDescription, version: &str) -> Check {
        let major = <Daemon as Protocol>::VERSION.major;
        let is_compatible = description.daemon_majors.contains(&major);
        let comparison = ReleaseVersion::compare(&description.version, version);
        let daemon_version = &description.version;
        let fix = Fix::UpdateDaemon {
            version: version.to_owned(),
        };

        if (ToolchainName::is_development(version) || ToolchainName::is_development(daemon_version))
            && daemon_version != version
            && is_compatible
        {
            return Check::new(
                CheckId::DaemonVersion,
                CheckState::Ok,
                Self::VERSION_TITLE,
                format!(
                    "The daemon is greybel {daemon_version}, another build than {version}, and accepts its requests."
                ),
            );
        }

        match (comparison, is_compatible) {
            (std::cmp::Ordering::Equal, true) => Check::new(
                CheckId::DaemonVersion,
                CheckState::Ok,
                Self::VERSION_TITLE,
                format!("The daemon is greybel {daemon_version}, as this Greybel."),
            ),
            (std::cmp::Ordering::Greater, true) => Check::new(
                CheckId::DaemonVersion,
                CheckState::Ok,
                Self::VERSION_TITLE,
                format!("The daemon is greybel {daemon_version}, newer than {version}, and accepts its requests."),
            ),
            (std::cmp::Ordering::Greater, false) => Check::new(
                CheckId::DaemonVersion,
                CheckState::Problem,
                Self::VERSION_TITLE,
                format!(
                    "The daemon is greybel {daemon_version}, which no longer accepts the requests of greybel {version}."
                ),
            )
            .with_manual("Update greybel, or stop the daemon with `greybel daemon stop`."),
            (std::cmp::Ordering::Less, true) => Check::new(
                CheckId::DaemonVersion,
                CheckState::Warning,
                Self::VERSION_TITLE,
                format!("The daemon is greybel {daemon_version}, older than {version}."),
            )
            .with_fix(fix),
            (_, false) => Check::new(
                CheckId::DaemonVersion,
                CheckState::Problem,
                Self::VERSION_TITLE,
                format!(
                    "The daemon is greybel {daemon_version}, which doesn't accept the requests of greybel {version}."
                ),
            )
            .with_fix(fix),
        }
    }
}
