//! Runs and debugs programs in a `greybel-runtime` that the machine's daemon starts, connected to the world server of
//! the launch's seed, which the daemon starts with it.

use std::borrow::Cow;
use std::future::Future;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::{LaunchError, ProgramConnection, ProgramLauncher, ProgramRequest};
use greybel_daemon_server::protocol::client::ChannelRole;
use greybel_documents_fs_provider::{DocumentServer, FsProvider};
use greybel_documents_host_provider::protocol::Editor as DocumentsEditor;
use greybel_io::Io;
use greybel_io_web::protocol::{Page, ProgramStart};
use greybel_runtime::protocol::{
    Breakpoint, Continue, Editor, Evaluate, Evaluation, EvaluationFailure, Exit, HookVersionNotice,
    InspectionFailure, Launch, LaunchFailure, LogMessage, Pause, Scope, Scopes, SetBreakpoints,
    SetVariable, SourceBreakpoint, StackFrame, StackTrace, Step, StepMode, StopNotice, Terminate,
    Variable, Variables,
};

use crate::{TerminalServer, WorldService};

/// The world a runtime's simulated launches run in.
#[derive(Clone, Debug)]
pub enum RuntimeWorld {
    /// The world server of the seed that the daemon runs for every client.
    Service(WorldService),
    /// A world server of the seed that the daemon runs for this runtime alone, in memory.
    Private(WorldService),
    /// The world server at an address.
    Address(String),
}

/// What the runtime reports while it runs a program.
pub trait RuntimeReport: 'static {
    /// The program stopped at a breakpoint, a step or on request.
    fn stop(&self, notice: StopNotice);

    /// A logpoint printed `message`.
    fn log(&self, message: &LogMessage<'_>);

    /// Grey Hack's message hook has another version than the one the runtime targets.
    fn hook_version(&self, notice: &HookVersionNotice<'_>);

    /// The program starts running, after its world is ready.
    fn program_start(&self) {}
}

/// A runtime that the daemon runs for this process, which is its editor: it handles the program's file reads with a
/// [`DocumentServer`], shows its terminal with a [`TerminalServer`], and controls it with the runtime protocol. The
/// runtime ends when this is dropped.
pub struct RuntimeClient {
    runner: Channel<Editor, StreamDriver>,
    _page: Channel<Page, StreamDriver>,
    _documents: Channel<DocumentsEditor, StreamDriver>,
    _connection: ProgramConnection,
}

impl RuntimeClient {
    /// File name of the runtime program.
    pub const PROGRAM: &str = "greybel-runtime";

    /// Has the daemon of `launcher` start a runtime whose simulated launches of `seed` run in `world`, showing its
    /// terminal on `io` and reading files through `documents`; without `seed`, it launches programs in Grey Hack only.
    ///
    /// # Errors
    ///
    /// Returns why the daemon couldn't start the runtime.
    pub async fn start(
        launcher: &ProgramLauncher,
        world: &RuntimeWorld,
        seed: Option<&str>,
        io: Io,
        documents: FsProvider,
        report: Rc<dyn RuntimeReport>,
    ) -> Result<Self, LaunchError> {
        let connection = launcher.launch(Self::request(world, seed)).await?;
        let transport = connection.transport().clone();
        let runner = Channel::<Editor, _>::new(&transport, ChannelOptions::default());
        let page = Channel::<Page, _>::new(&transport, ChannelOptions::default());
        let documents_channel =
            Channel::<DocumentsEditor, _>::new(&transport, ChannelOptions::default());

        TerminalServer::serve(&page, &io.stdout, io.stdin);
        DocumentServer::serve(&documents_channel, documents);
        Self::attach_report(&runner, &report);
        page.on::<ProgramStart>(move |_, _next| report.program_start());

        Ok(Self {
            runner,
            _page: page,
            _documents: documents_channel,
            _connection: connection,
        })
    }

    /// Launches the program and resolves at exit, retaining existing breakpoints.
    pub fn launch(
        &self,
        launch: &Launch<'_>,
    ) -> impl Future<Output = Result<Exit, LaunchFailure>> + 'static {
        let request = self.runner.send(launch);

        async move {
            match request {
                Ok(response) => response.await.map_err(|error| match error {
                    duplex_core::Error::Failure(failure) => failure,
                    error => LaunchFailure::Unreachable {
                        message: format!("the runtime ended: {error}"),
                    },
                }),
                Err(error) => Err(LaunchFailure::Unreachable {
                    message: format!("the runtime ended: {error}"),
                }),
            }
        }
    }

    /// Replaces breakpoints at `uri` and returns their verification results in input order.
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
            Ok(response) => response.await.unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    /// Resumes the stopped program until its next stop or exit.
    pub fn resume(&self) {
        let _ = self.runner.send(&Continue {});
    }

    /// Requests a debugger step with `mode`.
    pub fn step(&self, mode: StepMode) {
        let _ = self.runner.send(&Step { mode });
    }

    /// Pauses the running program at its next statement.
    pub fn pause(&self) {
        let _ = self.runner.send(&Pause {});
    }

    /// Terminates the active program and resolves its launch with [`Exit::Termination`].
    pub fn terminate(&self) {
        let _ = self.runner.send(&Terminate {});
    }

    /// Returns the stopped call stack, innermost frame first.
    pub fn stack_trace(
        &self,
    ) -> impl Future<Output = Result<Vec<StackFrame>, InspectionFailure>> + 'static {
        Self::inspection(self.runner.send(&StackTrace {}))
    }

    /// Returns the scopes of stopped frame `frame` ([`StackFrame::id`]).
    pub fn scopes(
        &self,
        frame: u32,
    ) -> impl Future<Output = Result<Vec<Scope>, InspectionFailure>> + 'static {
        Self::inspection(self.runner.send(&Scopes { frame }))
    }

    /// Returns the variables of the referenced scope, list, or map.
    pub fn variables(
        &self,
        reference: u32,
    ) -> impl Future<Output = Result<Vec<Variable>, InspectionFailure>> + 'static {
        Self::inspection(self.runner.send(&Variables { reference }))
    }

    /// Evaluates `code` in the stopped innermost frame; expressions return values and statements return `None`.
    pub fn evaluate(
        &self,
        code: String,
    ) -> impl Future<Output = Result<Option<Evaluation>, EvaluationFailure>> + 'static {
        Self::evaluation(self.runner.send(&Evaluate { code: code.into() }))
    }

    /// Evaluates `value`, assigns the referenced variable or collection item, and returns the updated variable.
    pub fn set_variable(
        &self,
        reference: u32,
        name: String,
        value: String,
    ) -> impl Future<Output = Result<Variable, EvaluationFailure>> + 'static {
        Self::evaluation(self.runner.send(&SetVariable {
            reference,
            name: name.into(),
            value: value.into(),
        }))
    }

    /// The runtime task, connected to the world server of `seed` that the daemon starts with it; without `seed`,
    /// without a world.
    fn request(world: &RuntimeWorld, seed: Option<&str>) -> ProgramRequest {
        let (arguments, services) = match (world, seed) {
            (_, None) => (Vec::new(), Vec::new()),
            (RuntimeWorld::Service(service), Some(seed)) => {
                (Vec::new(), vec![service.service_use(seed)])
            }
            (RuntimeWorld::Private(service), Some(seed)) => {
                (Vec::new(), vec![service.private_service_use(seed)])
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
                ProgramRequest::relay::<Editor>(ChannelRole::Provider),
                ProgramRequest::relay::<Page>(ChannelRole::Client),
                ProgramRequest::relay::<DocumentsEditor>(ChannelRole::Client),
            ],
        }
    }

    fn attach_report(runner: &Channel<Editor, StreamDriver>, report: &Rc<dyn RuntimeReport>) {
        runner.on::<StopNotice>({
            let report = Rc::clone(report);

            move |notice, _next| report.stop(notice.into_owned())
        });
        runner.on::<LogMessage<'static>>({
            let report = Rc::clone(report);

            move |message, _next| report.log(&message.into_owned())
        });
        runner.on::<HookVersionNotice<'static>>({
            let report = Rc::clone(report);

            move |notice, _next| report.hook_version(&notice.into_owned())
        });
    }

    async fn inspection<T, M>(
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

    async fn evaluation<T, M>(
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
