use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use greybel_runtime::protocol::{Exit, Launch, LaunchFailure, StopNotice};
use greybel_runtime_client::RuntimeClient;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::input::{InputRequest, ProgramInput};
use super::outcome::Outcome;
use super::screen::ScreenCapture;
use crate::server::request::HookVersionWarning;

type ExitFuture = Pin<Box<dyn Future<Output = Result<Exit, LaunchFailure>>>>;

pub struct ProgramRuntime {
    pub(super) runtime: RuntimeClient,
    pub(super) stops: UnboundedReceiver<StopNotice>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<ProgramInput>,
    pub(super) input_requests: Option<UnboundedReceiver<InputRequest>>,
    pub(super) hook_version_warning: Rc<RefCell<Option<HookVersionWarning>>>,
}

impl ProgramRuntime {
    pub const fn runtime(&self) -> &RuntimeClient {
        &self.runtime
    }

    pub fn launch(self, launch: &Launch<'_>) -> ProgramRun {
        self.input.start_now();

        ProgramRun {
            exit: Box::pin(self.runtime.launch(launch)),
            runtime: self.runtime,
            stops: self.stops,
            screen: self.screen,
            input: self.input,
            input_requests: self.input_requests,
            hook_version_warning: self.hook_version_warning,
        }
    }
}

pub struct ProgramRun {
    pub(super) runtime: RuntimeClient,
    pub(super) exit: ExitFuture,
    pub(super) stops: UnboundedReceiver<StopNotice>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<ProgramInput>,
    pub(super) input_requests: Option<UnboundedReceiver<InputRequest>>,
    pub(super) hook_version_warning: Rc<RefCell<Option<HookVersionWarning>>>,
}

pub enum ProgramEvent {
    Exit(Result<Exit, LaunchFailure>),
    Stop(StopNotice),
    Input(InputRequest),
    Deadline,
}

impl ProgramRun {
    pub const fn runtime(&self) -> &RuntimeClient {
        &self.runtime
    }

    pub async fn next_event(&mut self, deadline: Instant) -> ProgramEvent {
        let input_request = async {
            match &mut self.input_requests {
                Some(requests) => requests.recv().await,
                None => std::future::pending().await,
            }
        };

        tokio::select! {
            exit = &mut self.exit => ProgramEvent::Exit(exit),
            Some(notice) = self.stops.recv() => ProgramEvent::Stop(notice),
            Some(request) = input_request => ProgramEvent::Input(request),
            () = tokio::time::sleep_until(deadline) => ProgramEvent::Deadline,
        }
    }

    pub async fn terminate(&mut self) -> Result<Exit, LaunchFailure> {
        self.runtime.terminate();

        (&mut self.exit).await
    }

    pub async fn finish(mut self, deadline: Instant) -> Outcome {
        loop {
            match self.next_event(deadline).await {
                ProgramEvent::Exit(exit) => return self.create_outcome(exit, false),
                ProgramEvent::Stop(_) => self.runtime.resume(),
                ProgramEvent::Input(request) => request.cancel(),
                ProgramEvent::Deadline => {
                    let exit = self.terminate().await;

                    return self.create_outcome(exit, true);
                }
            }
        }
    }

    pub fn screen(&self) -> std::cell::Ref<'_, ScreenCapture> {
        self.screen.borrow()
    }

    pub fn notify_changes_to(&self, changes: std::sync::Arc<tokio::sync::Notify>) {
        self.screen.borrow_mut().notify_changes_to(changes);
    }

    pub fn input(&self) -> &ProgramInput {
        &self.input
    }

    pub fn create_outcome(&self, exit: Result<Exit, LaunchFailure>, is_timeout: bool) -> Outcome {
        let screen = self.screen.borrow();

        Outcome {
            screen: screen.plain.text(),
            rich_lines: screen.rich.lines().to_vec(),
            excess_units: screen.excess_units,
            exit,
            is_timeout,
            hook_version_warning: self.hook_version_warning.borrow_mut().take(),
        }
    }
}
