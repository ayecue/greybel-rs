use std::rc::Weak;

use duplex_core::NextNotification;

use super::super::{Daemon, Platform};
use super::TaskReport;
use crate::protocol::server::TaskProgress;
use crate::protocol::supervisor::{
    Log, LogRef, Output, OutputRef, Progress, ProgressRef, Ready, ReadyRef, State, StateRef,
    SupervisorRouter,
};

/// Handles the task-protocol messages of a task's program, on its own transport.
pub(super) struct TaskReportHandler<P: Platform> {
    daemon: Weak<Daemon<P>>,
    task: u64,
}

impl<P: Platform> TaskReportHandler<P> {
    pub(super) const fn new(daemon: Weak<Daemon<P>>, task: u64) -> Self {
        Self { daemon, task }
    }

    fn record(&self, report: TaskReport) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.tasks.record(self.task, report);
            daemon.publish(self.task);
        }
    }
}

impl<P: Platform> SupervisorRouter for TaskReportHandler<P> {
    fn on_progress(&self, message: ProgressRef<'_>, _next: NextNotification<Progress<'static>>) {
        self.record(TaskReport::Progress(TaskProgress {
            text: message.text.to_string(),
            current: message.current,
            total: message.total,
        }));
    }

    fn on_state(&self, message: StateRef<'_>, _next: NextNotification<State<'static>>) {
        self.record(TaskReport::State(message.text.to_string()));
    }

    fn on_output(&self, message: OutputRef<'_>, _next: NextNotification<Output<'static>>) {
        self.record(TaskReport::Output(message.text.to_string()));
    }

    fn on_log(&self, message: LogRef<'_>, _next: NextNotification<Log<'static>>) {
        self.record(TaskReport::Log(message.text.to_string()));
    }

    fn on_ready(&self, message: ReadyRef<'_>, _next: NextNotification<Ready<'static>>) {
        self.record(TaskReport::Ready(
            message.endpoint.as_ref().map(ToString::to_string),
        ));
    }
}
