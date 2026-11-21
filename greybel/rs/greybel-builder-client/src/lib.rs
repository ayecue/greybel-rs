//! The editor side of a Greybel builder that the daemon starts: [`BuilderClient`] builds, imports and transforms code
//! in it and handles its file reads.

use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stdio::StreamDriver;
use greybel_builder::protocol::{
    Build, BuildFailure, BuildResult, CheckGame, DeployProgress, Editor, GameSession,
    HookVersionNotice, Import, Transform,
};
use greybel_daemon_client::{LaunchError, ProgramConnection, ProgramLauncher, ProgramRequest};
use greybel_daemon_server::protocol::client::ChannelRole;
use greybel_documents_fs_provider::{DocumentServer, FsProvider};
use greybel_documents_host_provider::protocol::Editor as DocumentsEditor;

/// What the builder reports while it deploys a build into Grey Hack or imports files.
pub trait DeployReport {
    /// The message hook in the game has another version than the builder targets; the deployment continues.
    fn hook_version(&self, notice: &HookVersionNotice<'_>);

    /// The deployment started a stage or finished a file of it.
    fn progress(&self, progress: &DeployProgress<'_>);
}

/// Ignores every report.
impl DeployReport for () {
    fn hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn progress(&self, _progress: &DeployProgress<'_>) {}
}

/// A builder that the daemon runs for this process, which is its editor: it handles the builder's file reads with a
/// [`DocumentServer`] and passes deployment reports to a [`DeployReport`]. The builder ends when this is dropped.
pub struct BuilderClient {
    builder: Channel<Editor, StreamDriver>,
    _documents: Channel<DocumentsEditor, StreamDriver>,
    _connection: ProgramConnection,
}

impl BuilderClient {
    /// File name of the builder program.
    pub const PROGRAM: &str = "greybel-builder";

    /// Has the daemon of `launcher` start a builder that reads files through `documents` and reports deployments to
    /// `report`.
    ///
    /// # Errors
    ///
    /// Returns why the daemon couldn't start the builder.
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
                    ProgramRequest::relay::<Editor>(ChannelRole::Provider),
                    ProgramRequest::relay::<DocumentsEditor>(ChannelRole::Client),
                ],
            })
            .await?;
        let transport = connection.transport().clone();
        let builder = Channel::<Editor, _>::new(&transport, ChannelOptions::default());
        let documents_channel =
            Channel::<DocumentsEditor, _>::new(&transport, ChannelOptions::default());

        DocumentServer::serve(&documents_channel, documents);
        builder.on::<DeployProgress<'static>>({
            let report = Rc::clone(&report);

            move |progress, _next| report.progress(&progress.into_owned())
        });
        builder.on::<HookVersionNotice<'static>>(move |notice, _next| {
            report.hook_version(&notice.into_owned());
        });

        Ok(Self {
            builder,
            _documents: documents_channel,
            _connection: connection,
        })
    }

    /// Builds the entries of `build` and returns the built files.
    ///
    /// # Errors
    ///
    /// Returns the builder's failure, or [`BuildFailure::Unreachable`] when the builder ended.
    pub async fn build(&self, build: &Build<'_>) -> Result<BuildResult, BuildFailure> {
        Self::response(self.builder.send(build)).await
    }

    /// Imports the files of `import` into Grey Hack and returns how many it imported.
    ///
    /// # Errors
    ///
    /// Returns the builder's failure, or [`BuildFailure::Unreachable`] when the builder ended.
    pub async fn import(&self, import: &Import<'_>) -> Result<u32, BuildFailure> {
        Self::response(self.builder.send(import)).await
    }

    /// Transforms the code of `transform`.
    ///
    /// # Errors
    ///
    /// Returns the builder's failure, or [`BuildFailure::Unreachable`] when the builder ended.
    pub async fn transform(&self, transform: &Transform<'_>) -> Result<String, BuildFailure> {
        Self::response(self.builder.send(transform)).await
    }

    /// The state of the game whose message hook listens on `port`.
    ///
    /// # Errors
    ///
    /// Returns the builder's failure, or [`BuildFailure::Unreachable`] when the builder ended.
    pub async fn check_game(&self, port: u16) -> Result<GameSession, BuildFailure> {
        Self::response(self.builder.send(&CheckGame { port })).await
    }

    async fn response<T, M>(request: Result<M, duplex_core::Error>) -> Result<T, BuildFailure>
    where
        M: Future<Output = Result<T, duplex_core::Error<BuildFailure>>>,
    {
        let failure = |error: &dyn std::fmt::Display| BuildFailure::Unreachable {
            message: format!("the builder ended: {error}"),
        };

        match request {
            Ok(response) => response.await.map_err(|error| match error {
                duplex_core::Error::Failure(failure) => failure,
                error => failure(&error),
            }),
            Err(error) => Err(failure(&error)),
        }
    }
}
