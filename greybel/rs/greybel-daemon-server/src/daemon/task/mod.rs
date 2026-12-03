use std::rc::Rc;

use duplex_core::{Channel, Driver};
use futures_channel::oneshot;

mod control;
mod relays;
mod report;
mod start;
mod table;
mod text_tail;

pub(super) use relays::RelayRequest;
pub(super) use start::TaskStart;
pub(super) use table::TaskTable;
use text_tail::TextTail;

use super::bridge::ChannelBridge;
use crate::protocol::server::{TaskInfo, TaskOverview, TaskProgress};
use crate::protocol::supervisor::Supervisor;

pub(super) struct TaskEntry<D: Driver> {
    pub(super) info: TaskInfo,
    kill_callback: Option<Box<dyn FnOnce()>>,
    bridge: Option<Rc<ChannelBridge<D>>>,
    pub(super) controller: Option<u64>,
    termination: Option<String>,
    log: TextTail,
    output: TextTail,
    reports: Option<Channel<Supervisor, D>>,
    ready_sender: Option<oneshot::Sender<Option<String>>>,
    end_senders: Vec<oneshot::Sender<()>>,
}

impl<D: Driver> TaskEntry<D> {
    const LOG_LINES: usize = 20;
    const OUTPUT_LINES: usize = 40;
}

pub(super) enum TaskReport {
    Progress(TaskProgress),
    State(String),
    Output(String),
    Log(String),
    OutputLine(String),
    Ready(Option<String>),
}

impl TaskInfo {
    pub(super) fn to_overview(&self) -> TaskOverview {
        TaskOverview {
            id: self.id,
            program: self.description.program.clone(),
            kind: self.description.kind.clone(),
            title: self.description.title.clone(),
            group: self.description.group.clone(),
            detached: self.description.detached,
            start_time: self.start_time,
            end_time: self.end_time,
            end: self.end.clone(),
            pid: self.pid,
            toolchain_version: self.toolchain_version.clone(),
            service: self.service.clone(),
            has_controller: self.has_controller,
            progress: self.progress.clone(),
            state: self.state.clone(),
        }
    }
}
