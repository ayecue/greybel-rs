use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use duplex_core::Driver;
use futures_channel::oneshot;
use scheduler::{Clock as _, Scheduler as _};

use super::super::bridge::ChannelBridge;
use super::super::platform::ProgramEnd;
use super::super::{Daemon, Platform};
use super::{TaskEntry, TaskReport};
use crate::protocol::host::TaskSummary;
use crate::protocol::server::{AttachFailure, TaskEnd, TaskFailure, TaskInfo, TaskOverview};
use crate::protocol::supervisor;

/// The tasks of the daemon by id: the running ones and the [`TaskTable::HISTORY`] most recent ended ones.
pub(in crate::daemon) struct TaskTable<D: Driver> {
    entries: RefCell<BTreeMap<u64, TaskEntry<D>>>,
    next_id: Cell<u64>,
    /// Receivers of the moment no task runs any more.
    end_waiters: RefCell<Vec<oneshot::Sender<()>>>,
}

impl<D: Driver> Default for TaskTable<D> {
    fn default() -> Self {
        Self {
            entries: RefCell::default(),
            next_id: Cell::new(0),
            end_waiters: RefCell::default(),
        }
    }
}

impl<D: Driver> TaskTable<D> {
    /// Ended tasks retained for lists.
    const HISTORY: usize = 50;
    /// Time a program has to end after `Stop` before it is killed.
    const STOP_GRACE: Duration = Duration::from_secs(3);

    /// The id the next task gets.
    pub(super) fn next_id(&self) -> u64 {
        self.next_id.get() + 1
    }

    /// Records `entry`, whose id is [`Self::next_id`].
    pub(super) fn insert(&self, entry: TaskEntry<D>) {
        self.next_id.set(entry.info.id);
        self.entries.borrow_mut().insert(entry.info.id, entry);
    }

    pub(in crate::daemon) fn info(&self, id: u64) -> Option<TaskInfo> {
        self.entries
            .borrow()
            .get(&id)
            .map(|entry| entry.info.clone())
    }

    pub(in crate::daemon) fn controller(&self, id: u64) -> Option<u64> {
        self.entries
            .borrow()
            .get(&id)
            .and_then(|entry| entry.controller)
    }

    /// Running tasks, then ended ones, newest first.
    pub(in crate::daemon) fn list(&self) -> Vec<TaskOverview> {
        let entries = self.entries.borrow();
        let mut tasks: Vec<TaskOverview> = entries
            .values()
            .rev()
            .filter(|entry| entry.info.end.is_none())
            .map(|entry| entry.info.to_overview())
            .collect();

        tasks.extend(
            entries
                .values()
                .rev()
                .filter(|entry| entry.info.end.is_some())
                .map(|entry| entry.info.to_overview()),
        );

        tasks
    }

    /// The running tasks that aren't services.
    pub(in crate::daemon) fn active_programs(&self) -> Vec<TaskSummary> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.info.end.is_none() && entry.info.service.is_none())
            .map(|entry| TaskSummary {
                id: entry.info.id,
                title: entry.info.description.title.clone(),
            })
            .collect()
    }

    /// The ids of the running tasks.
    pub(in crate::daemon) fn active_ids(&self) -> Vec<u64> {
        self.entries
            .borrow()
            .iter()
            .filter(|(_, entry)| entry.info.end.is_none())
            .map(|(id, _)| *id)
            .collect()
    }

    /// Resolves once no task runs.
    pub(in crate::daemon) fn all_ends(&self) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();

        if self.has_active_tasks() {
            self.end_waiters.borrow_mut().push(sender);
        } else {
            let _ = sender.send(());
        }

        receiver
    }

    pub(in crate::daemon) fn has_active_tasks(&self) -> bool {
        self.entries
            .borrow()
            .values()
            .any(|entry| entry.info.end.is_none())
    }

    /// Releases the controller of task `id`; returns whether the task is detached, `None` for no running task.
    pub(in crate::daemon) fn release_controller(&self, id: u64) -> Option<bool> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries
            .get_mut(&id)
            .filter(|entry| entry.info.end.is_none())?;

        if let Some(bridge) = &entry.bridge {
            bridge.release();
        }

        entry.controller = None;
        entry.info.has_controller = false;

        Some(entry.info.description.detached)
    }

    /// Makes `connection` control running task `id`; returns the previous controller and the bridge to relay the
    /// task's channels with.
    pub(in crate::daemon) fn claim(
        &self,
        id: u64,
        connection: u64,
    ) -> Result<(Option<u64>, Rc<ChannelBridge<D>>), AttachFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries.get_mut(&id).ok_or(AttachFailure::UnknownTask)?;

        if entry.info.end.is_some() {
            return Err(AttachFailure::Inactive);
        }

        let bridge = entry
            .bridge
            .clone()
            .filter(|bridge| !bridge.is_empty())
            .ok_or(AttachFailure::NoRelay)?;
        let previous = entry.controller.replace(connection);

        entry.info.has_controller = true;

        Ok((previous.filter(|previous| *previous != connection), bridge))
    }

    /// Detaches running task `id` from `connection`, its controller; it continues to run.
    pub(in crate::daemon) fn detach(&self, id: u64, connection: u64) -> Result<(), TaskFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = Self::active_entry(&mut entries, id)?;

        if entry.controller != Some(connection) {
            return Err(TaskFailure::NoControl);
        }

        if let Some(bridge) = &entry.bridge {
            bridge.release();
        }

        entry.controller = None;
        entry.info.has_controller = false;
        entry.info.description.detached = true;

        Ok(())
    }

    /// Ends running task `id` with `reason`: requests its program to stop when it opened the task protocol, and
    /// kills it when it hasn't ended [`Self::STOP_GRACE`] later or doesn't report.
    pub(in crate::daemon) fn stop<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        id: u64,
        reason: &str,
    ) -> Result<(), TaskFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = Self::active_entry(&mut entries, id)?;

        entry.termination = Some(reason.to_owned());

        let is_requested = daemon.platform.launcher().ends_on_request()
            && entry.reports.as_ref().is_some_and(|reports| {
                reports.connection().is_some() && reports.send(&supervisor::Stop {}).is_ok()
            });

        if !is_requested {
            if let Some(kill) = entry.kill.take() {
                kill();
            }

            return Ok(());
        }

        let weak = Rc::downgrade(daemon);
        let scheduler = daemon.platform.scheduler();
        let sleep = scheduler.sleep(Self::STOP_GRACE);

        scheduler.spawn(Box::pin(async move {
            sleep.await;

            if let Some(daemon) = weak.upgrade() {
                daemon.tasks.kill(id);
            }
        }));

        Ok(())
    }

    fn kill(&self, id: u64) {
        let kill = self
            .entries
            .borrow_mut()
            .get_mut(&id)
            .and_then(|entry| entry.kill.take());

        if let Some(kill) = kill {
            kill();
        }
    }

    pub(in crate::daemon) fn kill_all(&self) {
        let kills: Vec<Box<dyn FnOnce()>> = self
            .entries
            .borrow_mut()
            .values_mut()
            .filter_map(|entry| {
                entry
                    .termination
                    .get_or_insert_with(|| "the daemon stopped".to_owned());

                entry.kill.take()
            })
            .collect();

        for kill in kills {
            kill();
        }
    }

    /// Records the end of task `id`'s program at `time`; returns its controller, which no longer controls it.
    pub(in crate::daemon) fn finish(&self, id: u64, end: ProgramEnd, time: u64) -> Option<u64> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries.get_mut(&id)?;

        entry.info.end = Some(match (&entry.termination, end) {
            (Some(reason), _) => TaskEnd::Termination {
                reason: reason.clone(),
            },
            (None, ProgramEnd::Exit { code }) => TaskEnd::Exit { code },
            (None, ProgramEnd::Failure { message }) => TaskEnd::Failure { message },
        });
        entry.info.end_time = Some(time);
        entry.info.pid = None;
        entry.info.has_controller = false;
        entry.kill = None;

        if let Some(bridge) = &entry.bridge {
            bridge.release();
        }

        entry.reports = None;
        entry.ready = None;

        let controller = entry.controller.take();

        Self::trim(&mut entries);

        let is_idle = entries.values().all(|entry| entry.info.end.is_some());

        drop(entries);

        if is_idle {
            for waiter in self.end_waiters.take() {
                let _ = waiter.send(());
            }
        }

        controller
    }

    /// Applies `report` to the record of running task `id`.
    pub(in crate::daemon) fn record(&self, id: u64, report: TaskReport) {
        let mut entries = self.entries.borrow_mut();
        let Some(entry) = entries
            .get_mut(&id)
            .filter(|entry| entry.info.end.is_none())
        else {
            return;
        };

        match report {
            TaskReport::Progress(progress) => entry.info.progress = Some(progress),
            TaskReport::State(text) => entry.info.state = Some(text),
            TaskReport::Output(text) => entry.info.output = Some(text),
            TaskReport::Log(text) => {
                entry.log.push(text);
                entry.info.log = entry.log.lines();
            }
            TaskReport::OutputLine(text) => {
                entry.output.push(text);
                entry.info.output = Some(entry.output.text());
            }
            TaskReport::Ready(endpoint) => {
                if let Some(ready) = entry.ready.take() {
                    let _ = ready.send(endpoint);
                }
            }
        }
    }

    fn active_entry(
        entries: &mut BTreeMap<u64, TaskEntry<D>>,
        id: u64,
    ) -> Result<&mut TaskEntry<D>, TaskFailure> {
        let entry = entries.get_mut(&id).ok_or(TaskFailure::UnknownTask)?;

        if entry.info.end.is_some() {
            return Err(TaskFailure::Inactive);
        }

        Ok(entry)
    }

    /// Removes the oldest ended tasks beyond [`Self::HISTORY`].
    fn trim(entries: &mut BTreeMap<u64, TaskEntry<D>>) {
        let inactive: Vec<u64> = entries
            .iter()
            .filter(|(_, entry)| entry.info.end.is_some())
            .map(|(id, _)| *id)
            .collect();

        for id in inactive
            .iter()
            .take(inactive.len().saturating_sub(Self::HISTORY))
        {
            entries.remove(id);
        }
    }

    /// The endpoint task `id`'s program reports as the service `key` with `Ready`; fails when the program ends first.
    pub(in crate::daemon) fn ready_receiver(
        &self,
        id: u64,
        key: &str,
    ) -> oneshot::Receiver<Option<String>> {
        let (sender, receiver) = oneshot::channel();

        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.ready = Some(sender);
            entry.info.service = Some(key.to_owned());
        }

        receiver
    }

    /// The log lines of task `id`, after `: `, for a failure message; empty without lines.
    pub(in crate::daemon) fn log_text(&self, id: u64) -> String {
        self.entries
            .borrow()
            .get(&id)
            .filter(|entry| !entry.info.log.is_empty())
            .map(|entry| format!(": {}", entry.info.log.join("; ")))
            .unwrap_or_default()
    }

    /// Versions of the toolchain the running tasks are from.
    pub(in crate::daemon) fn toolchain_versions(&self) -> Vec<String> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.info.end.is_none())
            .filter_map(|entry| entry.info.toolchain_version.clone())
            .collect()
    }
}
