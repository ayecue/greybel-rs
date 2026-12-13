use std::borrow::Cow;
use std::future::Future;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use greybel_daemon_client::{LaunchError, ProgramConnection, ProgramLauncher, ProgramRequest};
use greybel_daemon_server::protocol::client::ChannelRole;
use greybel_documents_fs_provider::{DocumentServer, FsProvider};
use greybel_documents_host_provider::protocol::Editor as DocumentsEditor;
use greybel_io::Io;
use greybel_io_web::PageGuiServer;
use greybel_io_web::protocol::{Page, ProgramStart};
use greybel_runtime::protocol::{
    Breakpoint, BreakpointReport, BreakpointResolution, CaptureGameTerminal, Continue, Editor,
    Evaluate, Evaluation, EvaluationFailure, Exit, GameCaptureFailure, GameImage, GameWindowCover,
    HookVersionNotice, InspectionFailure, Launch, LaunchFailure, LogMessage, Pause, ProfileReport,
    Scope, Scopes, SetBreakpoints, SetVariable, SourceBreakpoint, StackFrame, StackTrace, Step,
    StepMode, StopNotice, Terminate, Variable, Variables,
};

use crate::{TerminalServer, WorldService};

#[derive(Clone, Debug)]
pub enum RuntimeWorld {
    Service(WorldService),
    Private(WorldService),
    Address(String),
}

pub trait RuntimeReport: 'static {
    fn stop(&self, notice: StopNotice);

    fn log(&self, message: &LogMessage<'_>);

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn report_profile(&self, _report: &ProfileReport<'_>) {}

    fn report_breakpoint_resolution(&self, _resolution: BreakpointResolution<'static>) {}

    fn report_breakpoints(&self, _report: BreakpointReport<'static>) {}

    fn report_game_window_cover(&self, _cover: &GameWindowCover) {}

    fn report_program_start(&self) {}
}

pub struct RuntimeClient {
    runner: Channel<Editor, StreamDriver>,
    _page: Channel<Page, StreamDriver>,
    _documents: Channel<DocumentsEditor, StreamDriver>,
    _gui: PageGuiServer,
    connection: ProgramConnection,
}

impl RuntimeClient {
    pub const PROGRAM: &str = "greybel-runtime";

    pub async fn start(
        launcher: &ProgramLauncher,
        world: &RuntimeWorld,
        seed: Option<&str>,
        io: Io,
        documents: FsProvider,
        report: Rc<dyn RuntimeReport>,
    ) -> Result<Self, LaunchError> {
        let connection = launcher.launch(Self::create_request(world, seed)).await?;
        let transport = connection.transport().clone();
        let runner = Channel::<Editor, _>::new(&transport, ChannelOptions::default());
        let page = Channel::<Page, _>::new(&transport, ChannelOptions::default());
        let documents_channel =
            Channel::<DocumentsEditor, _>::new(&transport, ChannelOptions::default());

        let gui = PageGuiServer::serve(&page, io.gui);

        TerminalServer::serve(&page, &io.stdout, io.stdin);
        DocumentServer::serve(&documents_channel, documents);
        Self::attach_report(&runner, &report);
        page.subscribe::<ProgramStart>(move |_, _next| report.report_program_start());

        Ok(Self {
            runner,
            _page: page,
            _documents: documents_channel,
            _gui: gui,
            connection,
        })
    }

    pub fn launch(
        &self,
        launch: &Launch<'_>,
    ) -> impl Future<Output = Result<Exit, LaunchFailure>> + 'static {
        let request = self.runner.send(launch);
        let runner = self.runner.clone();
        let connection = self.connection.clone();

        async move {
            let mut message = match request {
                Ok(response) => match connection.await_startup(&runner, response).await {
                    Some(Ok(exit)) => return Ok(exit),
                    Some(Err(duplex_core::Error::Failure(failure))) => return Err(failure),
                    Some(Err(error)) => format!("the runtime ended: {error}"),
                    None => "the runtime ended during its start".to_owned(),
                },
                Err(error) => format!("the runtime ended: {error}"),
            };

            if let Some(details) = connection.describe_failure().await {
                message.push('\n');
                message.push_str(&details);
            }

            Err(LaunchFailure::Unreachable { message })
        }
    }

    pub fn capture_game_terminal(
        &self,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Result<GameImage, GameCaptureFailure>> + 'static {
        let request = self.runner.send(&CaptureGameTerminal { width, height });

        async move {
            match request {
                Ok(response) => response.await.map_err(|error| match error {
                    duplex_core::Error::Failure(failure) => failure,
                    error => GameCaptureFailure::Unavailable {
                        message: format!("the runtime ended: {error}"),
                    },
                }),
                Err(error) => Err(GameCaptureFailure::Unavailable {
                    message: format!("the runtime ended: {error}"),
                }),
            }
        }
    }

    pub async fn set_breakpoints(
        &self,
        uri: &str,
        breakpoints: &[SourceBreakpoint],
    ) -> Vec<Breakpoint> {
        let request = self.runner.send(&SetBreakpoints {
            uri: Cow::Borrowed(uri),
            breakpoints: Cow::Borrowed(breakpoints),
        });

        match request {
            Ok(response) => self
                .connection
                .await_startup(&self.runner, response)
                .await
                .and_then(Result::ok)
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn resume(&self) {
        let _ = self.runner.send(&Continue {});
    }

    pub fn step(&self, mode: StepMode) {
        let _ = self.runner.send(&Step { mode });
    }

    pub fn pause(&self) {
        let _ = self.runner.send(&Pause {});
    }

    pub fn terminate(&self) {
        let _ = self.runner.send(&Terminate {});
    }

    pub fn stack_trace(
        &self,
    ) -> impl Future<Output = Result<Vec<StackFrame>, InspectionFailure>> + 'static {
        Self::resolve_inspection(self.runner.send(&StackTrace {}))
    }

    pub fn scopes(
        &self,
        frame: u32,
    ) -> impl Future<Output = Result<Vec<Scope>, InspectionFailure>> + 'static {
        Self::resolve_inspection(self.runner.send(&Scopes { frame }))
    }

    pub fn variables(
        &self,
        reference: u32,
    ) -> impl Future<Output = Result<Vec<Variable>, InspectionFailure>> + 'static {
        Self::resolve_inspection(self.runner.send(&Variables { reference }))
    }

    pub fn evaluate(
        &self,
        code: String,
    ) -> impl Future<Output = Result<Option<Evaluation>, EvaluationFailure>> + 'static {
        Self::resolve_evaluation(self.runner.send(&Evaluate { code: code.into() }))
    }

    pub fn set_variable(
        &self,
        reference: u32,
        name: String,
        value: String,
    ) -> impl Future<Output = Result<Variable, EvaluationFailure>> + 'static {
        Self::resolve_evaluation(self.runner.send(&SetVariable {
            reference,
            name: name.into(),
            value: value.into(),
        }))
    }

    fn create_request(world: &RuntimeWorld, seed: Option<&str>) -> ProgramRequest {
        let (arguments, services) = match (world, seed) {
            (_, None) => (Vec::new(), Vec::new()),
            (RuntimeWorld::Service(service), Some(seed)) => {
                (Vec::new(), vec![service.create_service_use(seed)])
            }
            (RuntimeWorld::Private(service), Some(seed)) => {
                (Vec::new(), vec![service.create_private_service_use(seed)])
            }
            (RuntimeWorld::Address(address), Some(_)) => {
                (vec!["--world".to_owned(), address.clone()], Vec::new())
            }
        };

        ProgramRequest {
            program: Self::PROGRAM.to_owned(),
            arguments,
            kind: "run".to_owned(),
            title: "greybel run".to_owned(),
            services,
            relays: vec![
                ProgramRequest::create_relay::<Editor>(ChannelRole::Provider),
                ProgramRequest::create_relay::<Page>(ChannelRole::Client),
                ProgramRequest::create_relay::<DocumentsEditor>(ChannelRole::Client),
            ],
        }
    }

    fn attach_report(runner: &Channel<Editor, StreamDriver>, report: &Rc<dyn RuntimeReport>) {
        runner.subscribe::<StopNotice>({
            let report = Rc::clone(report);

            move |notice, _next| report.stop(notice.into_owned())
        });
        runner.subscribe::<LogMessage<'static>>({
            let report = Rc::clone(report);

            move |message, _next| report.log(&message.into_owned())
        });
        runner.subscribe::<HookVersionNotice<'static>>({
            let report = Rc::clone(report);

            move |notice, _next| report.report_hook_version(&notice.into_owned())
        });
        runner.subscribe::<ProfileReport<'static>>({
            let report = Rc::clone(report);

            move |profile, _next| report.report_profile(&profile.into_owned())
        });
        runner.subscribe::<BreakpointResolution<'static>>({
            let report = Rc::clone(report);

            move |resolution, _next| report.report_breakpoint_resolution(resolution.into_owned())
        });
        runner.subscribe::<BreakpointReport<'static>>({
            let report = Rc::clone(report);

            move |counts, _next| report.report_breakpoints(counts.into_owned())
        });
        runner.subscribe::<GameWindowCover>({
            let report = Rc::clone(report);

            move |cover, _next| report.report_game_window_cover(&cover)
        });
    }

    async fn resolve_inspection<T, M>(
        request: Result<M, duplex_core::Error>,
    ) -> Result<T, InspectionFailure>
    where
        M: Future<Output = Result<T, duplex_core::Error<InspectionFailure>>> + 'static,
    {
        match request {
            Ok(response) => response.await.map_err(|error| match error {
                duplex_core::Error::Failure(failure) => failure,
                _ => InspectionFailure::ActiveProgram,
            }),
            Err(_) => Err(InspectionFailure::ActiveProgram),
        }
    }

    async fn resolve_evaluation<T, M>(
        request: Result<M, duplex_core::Error>,
    ) -> Result<T, EvaluationFailure>
    where
        M: Future<Output = Result<T, duplex_core::Error<EvaluationFailure>>> + 'static,
    {
        match request {
            Ok(response) => response.await.map_err(|error| match error {
                duplex_core::Error::Failure(failure) => failure,
                _ => EvaluationFailure::ActiveProgram,
            }),
            Err(_) => Err(EvaluationFailure::ActiveProgram),
        }
    }
}
