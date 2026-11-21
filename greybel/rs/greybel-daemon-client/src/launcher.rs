//! Has the daemon start a program for this client and relay the program's channels here.

use std::path::PathBuf;

use duplex_core::{Peer, Protocol, Transport};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, RelayChannel, ServiceUse, Start, Stdio, TaskDescription, TaskInfo,
};

use crate::{ConnectFailure, DaemonClient, DaemonCommand};

/// Why the daemon couldn't start a program.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("the daemon can't be used: {0}")]
    Daemon(#[from] ConnectFailure),
    #[error("the daemon couldn't start {program}: {message}")]
    Start { program: String, message: String },
}

/// A program for the daemon to start: its file and arguments, how task lists show it, the services it connects to,
/// and the channels the daemon relays to this client.
#[derive(Clone, Debug)]
pub struct ProgramRequest {
    /// File name of the program in the launcher's program folder, without the platform's executable suffix, such as
    /// `greybel-runtime`.
    pub program: String,
    pub arguments: Vec<String>,
    /// What the program does, such as `run` or `build`.
    pub kind: String,
    pub title: String,
    pub services: Vec<ServiceUse>,
    pub relays: Vec<RelayChannel>,
}

impl ProgramRequest {
    /// The relay of `P`'s channel, in which the program has `program_role`.
    #[must_use]
    pub fn relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
        RelayChannel {
            channel: <P::Protocol as Protocol>::CHANNEL_ID,
            program_role,
        }
    }
}

/// A program the daemon runs for this client. Its channels are opened on [`Self::transport`]; the daemon ends the
/// program when this is dropped, as its controlling connection closes.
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

/// Starts programs of `program_folder` as tasks of the daemon of `access`, which `command` starts when none runs.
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

    /// Has the daemon start `request` on a connection of its own and relay its channels there.
    ///
    /// # Errors
    ///
    /// Returns why the daemon can't be used or couldn't start the program.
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
