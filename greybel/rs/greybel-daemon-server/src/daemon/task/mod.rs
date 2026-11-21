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
use crate::protocol::server::{TaskInfo, TaskProgress};
use crate::protocol::supervisor::Supervisor;

/// A task: its record, its program, the relay of its channels and who controls it.
pub(super) struct TaskEntry<D: Driver> {
    pub(super) info: TaskInfo,
    kill: Option<Box<dyn FnOnce()>>,
    bridge: Option<Rc<ChannelBridge<D>>>,
    pub(super) controller: Option<u64>,
    /// End to record once the program exits after a stop.
    termination: Option<String>,
    log: TextTail,
    output: TextTail,
    /// Task-protocol channel on the program's transport, once the program opened it.
    reports: Option<Channel<Supervisor, D>>,
    /// Receives the address of a service's program once it reports `Ready`.
    ready: Option<oneshot::Sender<Option<String>>>,
}

impl<D: Driver> TaskEntry<D> {
    /// Log lines retained per task.
    const LOG_LINES: usize = 20;
    /// Output lines of a text program retained per task.
    const OUTPUT_LINES: usize = 40;
}

/// A task-protocol report or a line of a text program's output.
pub(super) enum TaskReport {
    Progress(TaskProgress),
    State(String),
    Output(String),
    Log(String),
    OutputLine(String),
    /// A service's program accepts connections, at the address when it has one.
    Ready(Option<String>),
}
