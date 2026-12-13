//! The daemon-host protocol is implemented by every daemon version.

use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, ErrorCode};
use duplex_driver_stream::StreamDriver;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::admin::{
    Admin, DaemonDescription, HostCredentials, Shutdown, Update, UpdateFailure, UpdateResult,
};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::acknowledgement::Acknowledgement;
use crate::token::TokenHandshake;
use crate::{ConnectFailure, RequestFailure};

pub struct DaemonHostClient {
    channel: Channel<Admin, StreamDriver>,
    description: DaemonDescription,
}

impl DaemonHostClient {
    const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
    const UPDATE_TIMEOUT: Duration = Duration::from_secs(300);

    pub async fn connect(access: &DaemonAccess) -> Result<Self, ConnectFailure> {
        let port = access.port;

        TokenHandshake::new(access)
            .open(
                || async move {
                    TcpStream::connect(("127.0.0.1", port))
                        .await
                        .map_err(|_| ConnectFailure::from_refusal(access))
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
        let description =
            match timeout(Self::RESPONSE_TIMEOUT, Acknowledgement::receive(&channel)).await {
                Ok(Ok(Some(description))) => description,
                Ok(Err(failure)) if failure.code == ErrorCode::Denial => {
                    return Err(ConnectFailure::Denial {
                        port,
                        token_file: access.token_file.clone(),
                    });
                }
                Ok(Err(failure))
                    if matches!(
                        failure.code,
                        ErrorCode::ClosedChannel | ErrorCode::ConnectionLoss
                    ) =>
                {
                    return Err(ConnectFailure::from_closure(access));
                }
                Err(_) => return Err(ConnectFailure::from_timeout(access)),
                _ => return Err(ConnectFailure::NotDaemon { port }),
            };

        Ok(Self {
            channel,
            description,
        })
    }

    /// False when the daemon is absent, such as when a killed daemon's token file remains.
    pub async fn stop(access: &DaemonAccess) -> Result<bool, ConnectFailure> {
        match Self::connect(access).await {
            Ok(host) => {
                host.shutdown().await;

                Ok(true)
            }
            Err(ConnectFailure::Absent { .. }) => Ok(false),
            Err(failure) => Err(failure),
        }
    }

    #[must_use]
    pub const fn description(&self) -> &DaemonDescription {
        &self.description
    }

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

    pub async fn shutdown(&self) {
        if self.channel.send(&Shutdown {}).is_ok() {
            self.channel.close_event().await;
        }
    }
}
