use std::path::PathBuf;

use duplex_core::{Peer, Protocol, Transport};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, RelayChannel, ServiceUse, Start, Stdio, TaskDescription, TaskEnd, TaskInfo,
};

use crate::{ConnectFailure, DaemonClient, DaemonCommand};

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("the daemon can't be used: {0}")]
    Daemon(#[from] ConnectFailure),
    #[error("the daemon couldn't start {program}: {message}")]
    Start { program: String, message: String },
}

#[derive(Clone, Debug)]
pub struct ProgramRequest {
    pub program: String,
    pub arguments: Vec<String>,
    pub kind: String,
    pub title: String,
    pub services: Vec<ServiceUse>,
    pub relays: Vec<RelayChannel>,
}

impl ProgramRequest {
    #[must_use]
    pub fn create_relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
        RelayChannel {
            channel: <P::Protocol as Protocol>::CHANNEL_ID,
            program_role,
        }
    }
}

/// The daemon ends the program when this is dropped.
#[derive(Clone)]
pub struct ProgramConnection {
    client: DaemonClient,
    task: TaskInfo,
    daemon_log: PathBuf,
}

impl ProgramConnection {
    const LOG_TAIL_LINES: usize = 40;

    #[must_use]
    pub fn transport(&self) -> &Transport<StreamDriver> {
        self.client.transport()
    }

    #[must_use]
    pub const fn task(&self) -> &TaskInfo {
        &self.task
    }

    pub async fn describe_failure(&self) -> Option<String> {
        match self.client.describe(self.task.id).await {
            Ok(task) => {
                let mut details = Vec::new();

                match task.end {
                    Some(TaskEnd::Exit { code: Some(code) }) => {
                        details.push(format!("the runtime process exited with code {code}"));
                    }
                    Some(TaskEnd::Exit { code: None }) => {
                        details.push("the runtime process exited without an exit code".to_owned());
                    }
                    Some(TaskEnd::Termination { reason }) => {
                        details.push(format!("the runtime process was terminated: {reason}"));
                    }
                    Some(TaskEnd::Failure { message }) => {
                        details.push(format!("the runtime process failed: {message}"));
                    }
                    None => {}
                }

                if !task.log.is_empty() {
                    details.push(format!("runtime log:\n{}", task.log.join("\n")));
                }

                (!details.is_empty()).then(|| details.join("\n"))
            }
            Err(_) => std::fs::read_to_string(&self.daemon_log)
                .ok()
                .filter(|log| !log.trim().is_empty())
                .map(|log| Self::format_log_tail(&self.daemon_log, &log)),
        }
    }

    fn format_log_tail(path: &std::path::Path, log: &str) -> String {
        let mut lines: Vec<&str> = log.lines().rev().take(Self::LOG_TAIL_LINES).collect();

        lines.reverse();

        format!(
            "daemon log tail (up to {} lines) from {}:\n{}",
            Self::LOG_TAIL_LINES,
            path.display(),
            lines.join("\n")
        )
    }
}

#[derive(Clone, Debug)]
pub struct ProgramLauncher {
    access: DaemonAccess,
    command: DaemonCommand,
    program_folder: PathBuf,
}

impl ProgramLauncher {
    #[must_use]
    pub const fn new(
        access: DaemonAccess,
        command: DaemonCommand,
        program_folder: PathBuf,
    ) -> Self {
        Self {
            access,
            command,
            program_folder,
        }
    }

    #[must_use]
    pub const fn access(&self) -> &DaemonAccess {
        &self.access
    }

    #[must_use]
    pub const fn command(&self) -> &DaemonCommand {
        &self.command
    }

    pub async fn launch(&self, request: ProgramRequest) -> Result<ProgramConnection, LaunchError> {
        let client = DaemonClient::connect_or_start(&self.access, &self.command).await?;
        let daemon_log = self.access.log_path();
        let start = Start {
            task: TaskDescription {
                program: request.program.clone(),
                toolchain: None,
                program_folder: Some(self.program_folder.display().to_string()),
                arguments: request.arguments,
                folder: None,
                kind: request.kind,
                title: request.title,
                group: None,
                stdio: Stdio::Protocol,
                detached: false,
            },
            services: request.services.into(),
            relays: request.relays.into(),
        };
        let task = client
            .start(&start)
            .await
            .map_err(|failure| LaunchError::Start {
                program: request.program,
                message: failure.to_string(),
            })?;

        Ok(ProgramConnection {
            client,
            task,
            daemon_log,
        })
    }
}
