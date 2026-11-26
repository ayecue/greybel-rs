use std::path::PathBuf;

use duplex_core::{Peer, Protocol, Transport};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, RelayChannel, ServiceUse, Start, Stdio, TaskDescription, TaskInfo,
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
pub struct ProgramConnection {
    client: DaemonClient,
    task: TaskInfo,
}

impl ProgramConnection {
    #[must_use]
    pub fn transport(&self) -> &Transport<StreamDriver> {
        self.client.transport()
    }

    #[must_use]
    pub const fn task(&self) -> &TaskInfo {
        &self.task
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

        Ok(ProgramConnection { client, task })
    }
}
