use std::fmt;

use greybel_daemon_server::protocol::admin::{TaskSummary, UpdateFailure};

use crate::OpenFailure;

#[derive(Debug, Clone)]
pub struct Incompatibility {
    pub port: u16,
    pub version: Option<String>,
    pub failure: OpenFailure,
    pub is_update_automatic: bool,
}

impl Incompatibility {
    #[must_use]
    pub fn is_daemon_older(&self) -> bool {
        self.failure
            .version_refusal
            .as_ref()
            .is_some_and(duplex_core::VersionRefusal::is_provider_update)
    }
}

impl fmt::Display for Incompatibility {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "The Greybel daemon on port {}", self.port)?;

        if let Some(version) = &self.version {
            write!(formatter, " (greybel {version})")?;
        }

        write!(formatter, ": {}", self.failure)?;

        if self.is_daemon_older() && !self.is_update_automatic {
            formatter.write_str(
                " Run `greybel daemon update`, or let programs update it with `--daemon-auto-update`.",
            )?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct UpdateRefusal {
    pub port: u16,
    pub failure: Option<UpdateFailure>,
}

impl UpdateRefusal {
    fn write_tasks(formatter: &mut fmt::Formatter<'_>, tasks: &[TaskSummary]) -> fmt::Result {
        for (index, task) in tasks.iter().enumerate() {
            let separator = if index == 0 { "" } else { ", " };

            write!(formatter, "{separator}{} ({})", task.id, task.title)?;
        }

        Ok(())
    }
}

impl fmt::Display for UpdateRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let port = self.port;

        match &self.failure {
            Some(UpdateFailure::Busy { tasks }) => {
                write!(
                    formatter,
                    "The Greybel daemon on port {port} requires an update but has running tasks: "
                )?;
                Self::write_tasks(formatter, tasks)?;

                formatter.write_str(
                    ". Wait for them to end, or run `greybel daemon update --force`, which stops them.",
                )
            }
            Some(
                UpdateFailure::Toolchain { message }
                | UpdateFailure::Replacement { message }
                | UpdateFailure::Unavailable { message },
            ) => write!(
                formatter,
                "The Greybel daemon on port {port} couldn't be updated: {message}"
            ),
            None => write!(
                formatter,
                "The connection to the Greybel daemon on port {port} closed during its update"
            ),
        }
    }
}
