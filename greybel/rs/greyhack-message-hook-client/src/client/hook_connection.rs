use super::{Client, ClientError, ClientOptions};
use crate::protocol::PLUGIN_VERSION;
use crate::protocol::greyhack::StatusRpc;

#[derive(Debug, thiserror::Error)]
#[error("Grey Hack's message hook doesn't respond on port {port}: {source}")]
pub struct HookUnreachable {
    pub port: u16,
    #[source]
    pub source: ClientError,
}

#[derive(Debug)]
pub struct HookConnection {
    port: u16,
    client: Client,
    status: StatusRpc<'static>,
}

impl HookConnection {
    /// Connects and runs a health check; a failed health check closes the connection.
    pub async fn open(options: ClientOptions) -> Result<Self, HookUnreachable> {
        let port = options.port;
        let client = Client::connect(options)
            .await
            .map_err(|source| HookUnreachable { port, source })?;
        let status = Self::check_health(&client, port).await?;

        Ok(Self {
            port,
            client,
            status,
        })
    }

    /// Runs another health check; a failed one closes the connection.
    pub async fn check(&mut self) -> Result<(), HookUnreachable> {
        self.status = Self::check_health(&self.client, self.port).await?;

        Ok(())
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn client(&self) -> &Client {
        &self.client
    }

    #[must_use]
    pub fn status(&self) -> &StatusRpc<'static> {
        &self.status
    }

    /// The hook's plugin version when it differs from [`PLUGIN_VERSION`].
    #[must_use]
    pub fn version_mismatch(&self) -> Option<&str> {
        Some(self.status.plugin_version.as_ref()).filter(|version| *version != PLUGIN_VERSION)
    }

    pub async fn shutdown(&self) {
        self.client.shutdown().await;
    }

    async fn check_health(
        client: &Client,
        port: u16,
    ) -> Result<StatusRpc<'static>, HookUnreachable> {
        match client.health_check().await {
            Ok(status) => Ok(status),
            Err(source) => {
                client.shutdown().await;

                Err(HookUnreachable { port, source })
            }
        }
    }
}
