//! Administers a machine's daemon over the daemon-host protocol, which every version of the daemon speaks.

use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, ErrorCode};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::admin::{
    Admin, DaemonDescription, HostCredentials, Shutdown, Update, UpdateFailure, UpdateResult,
};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::acknowledgement::Acknowledgement;
use crate::token::TokenHandshake;
use crate::{ConnectFailure, RequestFailure};

/// A daemon-host connection to the daemon.
pub struct DaemonHostClient {
    channel: Channel<Admin, StreamDriver>,
    description: DaemonDescription,
}

impl DaemonHostClient {
    /// Time the daemon has to respond.
    const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
    /// Time an update has to install a version and start its daemon.
    const UPDATE_TIMEOUT: Duration = Duration::from_secs(300);

    /// Connects to the daemon of `access` with the token of its token file.
    ///
    /// # Errors
    ///
    /// Returns why the daemon can't be reached, [`ConnectFailure::Absent`] when nothing listens on the port.
    pub async fn connect(access: &DaemonAccess) -> Result<Self, ConnectFailure> {
        let port = access.port;

        TokenHandshake::new(access)
            .open(
                || async move {
                    TcpStream::connect(("127.0.0.1", port))
                        .await
                        .map_err(|_| ConnectFailure::Absent { port })
                },
                |stream, token| Self::open(access, stream, token),
            )
            .await
    }

    async fn open(
        access: &DaemonAccess,
        stream: TcpStream,
        token: String,
    ) -> Result<Self, ConnectFailure> {
        let port = access.port;
        let transport =
            StreamDriver::from_tcp(stream).map_err(|_| ConnectFailure::NotDaemon { port })?;
        let channel = Channel::<Admin, _>::open(
            &transport,
            ChannelOptions::default(),
            &HostCredentials { token },
        )
        .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let description = match timeout(Self::RESPONSE_TIMEOUT, Acknowledgement::of(&channel)).await
        {
            Ok(Ok(Some(description))) => description,
            Ok(Err(failure)) if failure.code == ErrorCode::Denial => {
                return Err(ConnectFailure::Denial {
                    port,
                    token_file: access.token_file.clone(),
                });
            }
            _ => return Err(ConnectFailure::NotDaemon { port }),
        };

        Ok(Self {
            channel,
            description,
        })
    }

    /// The daemon's version, process and running tasks, as of the connection.
    #[must_use]
    pub const fn description(&self) -> &DaemonDescription {
        &self.description
    }

    /// Replaces the daemon with the daemon of the newest release that meets `requirement`, else of `version`, else
    /// of the newest release; with `force`, the daemon stops running tasks first.
    ///
    /// # Errors
    ///
    /// Returns the daemon's refusal, such as running tasks without `force`, or a closed connection.
    pub async fn update(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
        force: bool,
    ) -> Result<UpdateResult, RequestFailure<UpdateFailure>> {
        let request = self
            .channel
            .send(&Update {
                version: version.map(Into::into),
                requirement: requirement.map(Into::into),
                force,
            })
            .map_err(|_| RequestFailure::Connection)?;

        match timeout(Self::UPDATE_TIMEOUT, request).await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(duplex_core::Error::Failure(failure))) => Err(RequestFailure::Refusal(failure)),
            _ => Err(RequestFailure::Connection),
        }
    }

    /// Ends every task and stops the daemon; resolves once the daemon closed the connection.
    pub async fn shutdown(&self) {
        if self.channel.send(&Shutdown {}).is_ok() {
            self.channel.close_event().await;
        }
    }
}
