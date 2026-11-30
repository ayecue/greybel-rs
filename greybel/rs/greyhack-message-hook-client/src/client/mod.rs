mod build;
mod connection;
mod context;
mod error;
mod hub;
mod id;
mod options;
mod subscription;

use std::sync::Arc;
use std::time::Duration;

pub use build::{Build, BuildOutcome};
use connection::Connection;
pub use context::{CaptureOptions, Context, ContextOptions, Evaluation, RuntimeState};
pub use error::ClientError;
use hub::Hub;
use id::IdGenerator;
pub use options::ClientOptions;
pub use subscription::{Filter, Subscription};
use tokio::sync::Mutex;

use crate::protocol::GreybelNotification;
use crate::protocol::greyhack::{
    DeleteFileRpc, Greybel, HealthCheckRpc, ProfileCapabilityRpc, ProfileSupportRpc, ReadFileRpc,
    StatusRpc, TerminalImageCapabilityRpc, TerminalImageSupportRpc, TerminalSizeReportRpc,
    TerminalSizeRpc,
};

struct ClientState {
    hub: Arc<Hub>,
    connection: Mutex<Option<Connection>>,
    request_timeout: Duration,
    ids: IdGenerator,
}

impl Drop for ClientState {
    fn drop(&mut self) {
        self.hub.close();
    }
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<ClientState>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("connected", &self.is_connected())
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Hooks older than a capability don't respond to its request, so the wait is short.
    const CAPABILITY_TIMEOUT: Duration = Duration::from_secs(2);

    pub async fn connect(options: ClientOptions) -> Result<Self, ClientError> {
        let hub = Arc::new(Hub::default());
        let connection = Connection::connect(&options, Arc::clone(&hub)).await?;

        Ok(Self {
            inner: Arc::new(ClientState {
                hub,
                connection: Mutex::new(Some(connection)),
                request_timeout: options.request_timeout,
                ids: IdGenerator::default(),
            }),
        })
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        !self.inner.hub.is_closed()
    }

    #[must_use]
    pub fn request_timeout(&self) -> Duration {
        self.inner.request_timeout
    }

    pub fn subscribe(
        &self,
        filter: impl Fn(&GreybelNotification) -> bool + Send + Sync + 'static,
    ) -> Subscription {
        self.inner.hub.subscribe(Box::new(filter))
    }

    pub async fn send<M>(&self, message: &M) -> Result<(), ClientError>
    where
        M: duplex_core::Message<Sender = Greybel>
            + duplex_core::OutboundMessage<typecast_binary::Binary>
            + Clone
            + Send
            + 'static,
    {
        if !self.is_connected() {
            return Err(ClientError::Disconnect);
        }

        let connection = self.inner.connection.lock().await;
        let connection = connection.as_ref().ok_or(ClientError::Disconnect)?;
        let message = message.clone();

        connection
            .send(Box::new(move |channel| channel.send(&message).map(drop)))
            .await
    }

    pub async fn request<M>(
        &self,
        message: &M,
        matches: impl Fn(&GreybelNotification) -> bool + Send + Sync + 'static,
        timeout: Option<Duration>,
    ) -> Result<GreybelNotification, ClientError>
    where
        M: duplex_core::Message<Sender = Greybel>
            + duplex_core::OutboundMessage<typecast_binary::Binary>
            + Clone
            + Send
            + 'static,
    {
        let request_id = i32::try_from(M::ID).unwrap_or(i32::MAX);
        let mut subscription = self.subscribe(move |notification| {
            matches(notification)
                || matches!(notification, GreybelNotification::RefusedRequestRpc(refusal) if refusal.request == request_id)
        });

        self.send(message).await?;

        match subscription
            .receive_message(Some(timeout.unwrap_or(self.inner.request_timeout)))
            .await?
        {
            GreybelNotification::RefusedRequestRpc(refusal) => {
                Err(ClientError::RequestRefusal(refusal.reason.into_owned()))
            }
            notification => Ok(notification),
        }
    }

    pub async fn health_check(&self) -> Result<StatusRpc<'static>, ClientError> {
        let notification = self
            .request(
                &HealthCheckRpc {},
                |n| matches!(n, GreybelNotification::StatusRpc(_)),
                None,
            )
            .await?;

        match notification {
            GreybelNotification::StatusRpc(status) => Ok(status),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    /// The terminal's text area in the player's game; an older hook doesn't respond, so this waits at most the
    /// capability timeout.
    pub async fn terminal_size(&self) -> Result<TerminalSizeReportRpc, ClientError> {
        let notification = self
            .request(
                &TerminalSizeRpc {},
                |n| matches!(n, GreybelNotification::TerminalSizeReportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::TerminalSizeReportRpc(report) => Ok(report),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn terminal_image_capability(&self) -> Result<TerminalImageSupportRpc, ClientError> {
        let notification = self
            .request(
                &TerminalImageCapabilityRpc {},
                |n| matches!(n, GreybelNotification::TerminalImageSupportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::TerminalImageSupportRpc(capability) => Ok(capability),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn profile_capability(&self) -> Result<ProfileSupportRpc, ClientError> {
        let notification = self
            .request(
                &ProfileCapabilityRpc {},
                |n| matches!(n, GreybelNotification::ProfileSupportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::ProfileSupportRpc(capability) => Ok(capability),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn create_build(
        &self,
        destination: &str,
        resource_destination: &str,
        auto_compile: bool,
    ) -> Result<Build, ClientError> {
        Build::create(
            self.clone(),
            destination,
            resource_destination,
            auto_compile,
        )
        .await
    }

    /// Writes text files below `folder` on the player's computer, as a build that compiles nothing; paths are
    /// relative to `folder`.
    pub async fn write_files<'a>(
        &self,
        folder: &str,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<BuildOutcome, ClientError> {
        const UPLOADS_IN_FLIGHT: usize = 32;

        let build = self.create_build(folder, folder, false).await?;
        let paths: Vec<(String, &str)> = files
            .into_iter()
            .map(|(path, content)| (format!("/{path}"), content))
            .collect();
        let outcome = async {
            build
                .add_resources(
                    paths
                        .iter()
                        .map(|(path, content)| (path.as_str(), *content)),
                    UPLOADS_IN_FLIGHT,
                    |_| {},
                )
                .await?;

            build.perform_and_track(None, |_| {}).await
        }
        .await;
        let _ = build.dispose().await;

        outcome
    }

    /// A text file of the player's computer; `None` when it is missing or a folder. An older hook doesn't respond, so
    /// this waits at most the capability timeout.
    pub async fn read_file(&self, path: &str) -> Result<Option<String>, ClientError> {
        let requested_path = path.to_owned();
        let notification = self
            .request(
                &ReadFileRpc {
                    path: path.to_owned().into(),
                },
                move |n| matches!(n, GreybelNotification::FileContentRpc(response) if response.path == requested_path),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::FileContentRpc(response) => {
                Ok(response.found.then(|| response.content.into_owned()))
            }
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    /// Deletes a file of the player's computer; a missing file counts as deleted.
    pub async fn delete_file(&self, path: &str) -> Result<(), ClientError> {
        let requested_path = path.to_owned();
        let notification = self
            .request(
                &DeleteFileRpc {
                    path: path.to_owned().into(),
                },
                move |n| matches!(n, GreybelNotification::DeletedFileRpc(response) if response.path == requested_path),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::DeletedFileRpc(response) if response.error_message.is_empty() => {
                Ok(())
            }
            GreybelNotification::DeletedFileRpc(response) => Err(ClientError::FileRefusal(
                response.error_message.into_owned(),
            )),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn create_context(&self, options: ContextOptions) -> Result<Context, ClientError> {
        Context::create(self.clone(), options).await
    }

    pub async fn shutdown(&self) {
        self.inner.connection.lock().await.take();
        self.inner.hub.close();
    }

    fn generate_id(&self) -> String {
        self.inner.ids.generate()
    }
}
