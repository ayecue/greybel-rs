use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use greybel_builder::protocol::{
    Build, BuildFailure, BuildResult, CheckGame, DeployProgress, Editor, GameSession,
    HookVersionNotice, Import, Transform,
};
use greybel_daemon_client::{LaunchError, ProgramConnection, ProgramLauncher, ProgramRequest};
use greybel_daemon_server::protocol::client::ChannelRole;
use greybel_documents_fs_provider::{DocumentServer, FsProvider};
use greybel_documents_host_provider::protocol::Editor as DocumentsEditor;

pub trait DeployReport {
    /// The game's message hook version differs from the builder's; the deployment continues.
    fn report_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn report_progress(&self, progress: &DeployProgress<'_>);
}

impl DeployReport for () {
    fn report_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn report_progress(&self, _progress: &DeployProgress<'_>) {}
}

pub struct BuilderClient {
    builder: Channel<Editor, StreamDriver>,
    _documents: Channel<DocumentsEditor, StreamDriver>,
    connection: ProgramConnection,
}

impl BuilderClient {
    pub const PROGRAM: &str = "greybel-builder";

    pub async fn start(
        launcher: &ProgramLauncher,
        documents: FsProvider,
        report: Rc<dyn DeployReport>,
    ) -> Result<Self, LaunchError> {
        let connection = launcher
            .launch(ProgramRequest {
                program: Self::PROGRAM.to_owned(),
                arguments: Vec::new(),
                kind: "build".to_owned(),
                title: "greybel build".to_owned(),
                services: Vec::new(),
                relays: vec![
                    ProgramRequest::create_relay::<Editor>(ChannelRole::Provider),
                    ProgramRequest::create_relay::<DocumentsEditor>(ChannelRole::Client),
                ],
            })
            .await?;
        let transport = connection.transport().clone();
        let builder = Channel::<Editor, _>::new(&transport, ChannelOptions::default());
        let documents_channel =
            Channel::<DocumentsEditor, _>::new(&transport, ChannelOptions::default());

        DocumentServer::serve(&documents_channel, documents);
        builder.subscribe::<DeployProgress<'static>>({
            let report = Rc::clone(&report);

            move |progress, _next| report.report_progress(&progress.into_owned())
        });
        builder.subscribe::<HookVersionNotice<'static>>(move |notice, _next| {
            report.report_hook_version(&notice.into_owned());
        });

        Ok(Self {
            builder,
            _documents: documents_channel,
            connection,
        })
    }

    pub async fn build(&self, build: &Build<'_>) -> Result<BuildResult, BuildFailure> {
        self.await_response(self.builder.send(build)).await
    }

    pub async fn import(&self, import: &Import<'_>) -> Result<u32, BuildFailure> {
        self.await_response(self.builder.send(import)).await
    }

    pub async fn transform(&self, transform: &Transform<'_>) -> Result<String, BuildFailure> {
        self.await_response(self.builder.send(transform)).await
    }

    pub async fn check_game(&self, port: u16) -> Result<GameSession, BuildFailure> {
        self.await_response(self.builder.send(&CheckGame { port }))
            .await
    }

    async fn await_response<T, M>(
        &self,
        request: Result<M, duplex_core::Error>,
    ) -> Result<T, BuildFailure>
    where
        M: Future<Output = Result<T, duplex_core::Error<BuildFailure>>>,
    {
        let failure = |error: &dyn std::fmt::Display| BuildFailure::Unreachable {
            message: format!("the builder ended: {error}"),
        };
        let response = match request {
            Ok(response) => self.connection.await_startup(&self.builder, response).await,
            Err(error) => return Err(failure(&error)),
        };

        match response {
            Some(response) => response.map_err(|error| match error {
                duplex_core::Error::Failure(failure) => failure,
                error => failure(&error),
            }),
            None => {
                let mut message = "the builder ended during its start".to_owned();

                if let Some(details) = self.connection.describe_failure().await {
                    message.push('\n');
                    message.push_str(&details);
                }

                Err(BuildFailure::Unreachable { message })
            }
        }
    }
}
