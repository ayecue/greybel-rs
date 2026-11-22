use std::time::Duration;

use duplex_core::Message;
use typedef_core::Bytes;

use super::{Client, ClientError, Subscription};
use crate::protocol::greyhack::{
    AddResourceToBuildRpc, AddScriptToBuildRpc, BuildFinishedRpc, BuildStateClientRpc,
    BuildStateServerRpc, CreateBuildRpc, DisposeBuildRpc, DisposedBuildRpc, Greybel,
    PerformBuildRpc,
};
use crate::protocol::{BuildProgress, BuildState, GreybelNotification, Payload, ScriptType};

#[derive(Debug, Clone, PartialEq)]
pub enum BuildOutcome {
    Completion(BuildFinishedRpc<'static>),
    Disposal(DisposedBuildRpc<'static>),
}

impl BuildOutcome {
    #[must_use]
    pub fn state(&self) -> BuildState {
        BuildState::from(match self {
            Self::Completion(m) => m.state,
            Self::Disposal(m) => m.state,
        })
    }

    #[must_use]
    pub fn output(&self) -> String {
        match self {
            Self::Completion(m) => m.output.text(),
            Self::Disposal(m) => m.output.text(),
        }
    }

    #[must_use]
    pub fn error_message(&self) -> &str {
        match self {
            Self::Completion(m) => &m.error_message,
            Self::Disposal(m) => &m.error_message,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Build {
    client: Client,
    build_id: String,
}

impl Build {
    pub(super) async fn create(
        client: Client,
        destination: &str,
        resource_destination: &str,
        auto_compile: bool,
    ) -> Result<Self, ClientError> {
        let build_id = client.new_id();
        let request = CreateBuildRpc {
            build_id: build_id.clone().into(),
            destination: destination.to_owned().into(),
            resource_destination: resource_destination.to_owned().into(),
            auto_compile,
        };
        let target_id = build_id.clone();
        let notification = client
            .request(
                &request,
                move |n| matches!(n, GreybelNotification::CreatedBuildRpc(m) if m.build_id == target_id),
                None,
            )
            .await?;
        let GreybelNotification::CreatedBuildRpc(reply) = notification else {
            return Err(ClientError::UnexpectedResponse(notification.name()));
        };

        Ok(Self {
            client,
            build_id: reply.build_id.into_owned(),
        })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.build_id
    }

    #[must_use]
    pub fn events(&self) -> Subscription {
        let id = self.build_id.clone();

        self.client.subscribe(move |n| n.belongs_to_build(&id))
    }

    async fn request<M>(
        &self,
        request: M,
        predicate: fn(&GreybelNotification) -> bool,
    ) -> Result<GreybelNotification, ClientError>
    where
        M: Message<Sender = Greybel>
            + duplex_core::OutboundMessage<typecast_binary::Binary>
            + Clone
            + Send
            + 'static,
    {
        let id = self.build_id.clone();

        self.client
            .request(
                &request,
                move |n| predicate(n) && n.belongs_to_build(&id),
                None,
            )
            .await
    }

    pub async fn add_resource(&self, location: &str, content: &str) -> Result<(), ClientError> {
        let request = AddResourceToBuildRpc {
            build_id: self.build_id.clone().into(),
            location: location.to_owned().into(),
            zip_content: Bytes::from_text(content),
        };

        self.request(request, |n| {
            matches!(n, GreybelNotification::AddedResourceToBuildRpc(_))
        })
        .await
        .map(drop)
    }

    /// Adds `files` (location and content) with up to `in_flight` requests sent before their responses arrive;
    /// the hook handles one connection's messages in arrival order. Calls `on_response` with the count of added files
    /// after each response.
    pub async fn add_resources<'a>(
        &self,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        in_flight: usize,
        mut on_response: impl FnMut(u32),
    ) -> Result<(), ClientError> {
        let id = self.build_id.clone();
        let mut responses = self.client.subscribe(move |n| {
            matches!(n, GreybelNotification::AddedResourceToBuildRpc(_)) && n.belongs_to_build(&id)
        });
        let timeout = Some(self.client.request_timeout());
        let mut request_count = 0_u32;
        let mut response_count = 0_u32;

        for (location, content) in files {
            if (request_count - response_count) as usize >= in_flight.max(1) {
                responses.next_message(timeout).await?;
                response_count += 1;
                on_response(response_count);
            }

            self.client
                .send(&AddResourceToBuildRpc {
                    build_id: self.build_id.clone().into(),
                    location: location.to_owned().into(),
                    zip_content: Bytes::from_text(content),
                })
                .await?;
            request_count += 1;
        }

        while response_count < request_count {
            responses.next_message(timeout).await?;
            response_count += 1;
            on_response(response_count);
        }

        Ok(())
    }

    pub async fn add_script(
        &self,
        script_type: ScriptType,
        content: &str,
    ) -> Result<(), ClientError> {
        let request = AddScriptToBuildRpc {
            build_id: self.build_id.clone().into(),
            r#type: script_type.into(),
            zip_content: Bytes::from_text(content),
        };

        self.request(request, |n| {
            matches!(n, GreybelNotification::AddedScriptToBuildRpc(_))
        })
        .await
        .map(drop)
    }

    pub async fn perform(&self) -> Result<(), ClientError> {
        self.client
            .send(&PerformBuildRpc {
                build_id: self.build_id.clone().into(),
            })
            .await
    }

    pub async fn perform_and_wait(
        &self,
        timeout: Option<Duration>,
    ) -> Result<BuildOutcome, ClientError> {
        self.perform_and_track(timeout, |_| {}).await
    }

    /// Performs the build, passes each message-hook progress report to `progress`, and waits up to `timeout` for
    /// completion or disposal. Older message hooks do not report progress.
    pub async fn perform_and_track(
        &self,
        timeout: Option<Duration>,
        mut progress: impl FnMut(BuildProgress),
    ) -> Result<BuildOutcome, ClientError> {
        let id = self.build_id.clone();
        let mut subscription = self.client.subscribe(move |n| {
            matches!(
                n,
                GreybelNotification::BuildFinishedRpc(_)
                    | GreybelNotification::DisposedBuildRpc(_)
                    | GreybelNotification::BuildProgressRpc(_)
            ) && n.belongs_to_build(&id)
        });

        self.perform().await?;

        let outcome = async {
            loop {
                match subscription.next_message(None).await? {
                    GreybelNotification::BuildProgressRpc(m) => progress(BuildProgress::from(&m)),
                    GreybelNotification::BuildFinishedRpc(m) => {
                        return Ok(BuildOutcome::Completion(m));
                    }
                    GreybelNotification::DisposedBuildRpc(m) => {
                        return Ok(BuildOutcome::Disposal(m));
                    }
                    other => return Err(ClientError::UnexpectedResponse(other.name())),
                }
            }
        };

        match timeout {
            Some(limit) => tokio::time::timeout(limit, outcome)
                .await
                .map_err(|_| ClientError::Timeout(limit))?,
            None => outcome.await,
        }
    }

    pub async fn state(&self) -> Result<BuildStateClientRpc<'static>, ClientError> {
        let request = BuildStateServerRpc {
            build_id: self.build_id.clone().into(),
        };

        match self
            .request(request, |n| {
                matches!(n, GreybelNotification::BuildStateClientRpc(_))
            })
            .await?
        {
            GreybelNotification::BuildStateClientRpc(m) => Ok(m),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn dispose(&self) -> Result<DisposedBuildRpc<'static>, ClientError> {
        let request = DisposeBuildRpc {
            build_id: self.build_id.clone().into(),
        };

        match self
            .request(request, |n| {
                matches!(n, GreybelNotification::DisposedBuildRpc(_))
            })
            .await?
        {
            GreybelNotification::DisposedBuildRpc(m) => Ok(m),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }
}
