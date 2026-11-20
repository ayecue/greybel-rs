use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use greybel_runtime::Controller;
use greybel_runtime::protocol::{Exit, LaunchFailure, StopNotice};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::host::ProgramHost;
use super::outcome::Outcome;
use super::screen::ScreenCapture;
use crate::server::request::HookVersionWarning;

type ExitFuture = Pin<Box<dyn Future<Output = Result<Exit, LaunchFailure>>>>;

/// A launched program, its debugger and its captured terminal.
pub struct ProgramRun {
    pub(super) controller: Controller<ProgramHost>,
    pub(super) exit: ExitFuture,
    pub(super) stops: UnboundedReceiver<StopNotice>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<RefCell<VecDeque<String>>>,
    pub(super) hook_version_warning: Rc<RefCell<Option<HookVersionWarning>>>,
}

/// The next event of a running program.
pub enum ProgramEvent {
    Exit(Result<Exit, LaunchFailure>),
    /// The debugger stopped it; it continues after `resume` or `step`.
    Stop(StopNotice),
    /// The deadline passed while it was running.
    Deadline,
}

impl ProgramRun {
    pub const fn controller(&self) -> &Controller<ProgramHost> {
        &self.controller
    }

    /// Waits for the program to exit or stop, or for `deadline`.
    pub async fn next_event(&mut self, deadline: Instant) -> ProgramEvent {
        tokio::select! {
            exit = &mut self.exit => ProgramEvent::Exit(exit),
            Some(notice) = self.stops.recv() => ProgramEvent::Stop(notice),
            () = tokio::time::sleep_until(deadline) => ProgramEvent::Deadline,
        }
    }

    /// Ends the program and waits for its exit.
    pub async fn terminate(&mut self) -> Result<Exit, LaunchFailure> {
        self.controller.terminate();

        (&mut self.exit).await
    }

    /// Runs until exit, resuming at debugger stops, or terminates the program at `deadline`.
    pub async fn finish(mut self, deadline: Instant) -> Outcome {
        loop {
            match self.next_event(deadline).await {
                ProgramEvent::Exit(exit) => return self.outcome(exit, false),
                ProgramEvent::Stop(_) => self.controller.resume(),
                ProgramEvent::Deadline => {
                    let exit = self.terminate().await;

                    return self.outcome(exit, true);
                }
            }
        }
    }

    pub fn add_input(&self, lines: impl IntoIterator<Item = String>) {
        self.input.borrow_mut().extend(lines);
    }

    /// The terminal's plain text.
    pub fn text(&self) -> String {
        self.screen.borrow().plain.text()
    }

    /// The outcome of an `exit`, with `is_timeout` when the deadline ended the program.
    pub fn outcome(&self, exit: Result<Exit, LaunchFailure>, is_timeout: bool) -> Outcome {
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
