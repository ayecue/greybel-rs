//! The daemon over a [`Platform`]: it starts programs as tasks, relays their channels to the connections that control
//! them, records what they report, runs services that tasks connect to, and stops after an idle time. [`Daemon`]
//! routes the requests of its connections to its domains: connections, tasks, services, toolchains and updates.

mod bridge;
mod connection;
mod host;
mod platform;
mod service;
mod task;
mod toolchain;
mod update;

use std::cell::RefCell;
use std::pin::pin;
use std::rc::{Rc, Weak};
use std::time::Duration;

use connection::{ConnectionHandler, ConnectionTable};
use duplex_core::{Channel, ChannelOptions, Transport};
use futures_channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures_util::StreamExt as _;
use futures_util::future::{Either, select};
use host::HostHandler;
pub use platform::{
    ConnectionPolicy, DaemonReplacement, Platform, ProgramEnd, ProgramInstance, ProgramLauncher,
    ProgramLocation, ServiceLink, TextLine, TextStream, ToolchainInstallation, ToolchainProvider,
    Unavailable, UpdateTarget,
};
use scheduler::Clock as _;
use service::ServiceRegistry;
use task::{RelayRequest, TaskTable};
use toolchain::ToolchainService;
use update::UpdateService;

use crate::protocol::host::{Host, HostRouter as _};
use crate::protocol::server::{
    Server, ServerRouter as _, Start, StartFailure, TaskChange, TaskInfo,
};

/// What wakes the daemon's [`Daemon::run`] loop.
enum DaemonEvent {
    /// A connection or a task started or ended.
    Activity,
    Shutdown,
}

/// Why the daemon stops serving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DaemonEnd {
    /// No connection and no task for the idle timeout: the daemon stops once the connections it accepted meanwhile
    /// close and their tasks end.
    Idle,
    /// `Shutdown` or an update: the daemon stops its tasks and stops.
    Shutdown,
}

/// The daemon's state, shared by its connection and task handlers.
pub struct Daemon<P: Platform> {
    this: Weak<Self>,
    platform: P,
    idle_timeout: Option<Duration>,
    connections: ConnectionTable<P>,
    tasks: TaskTable<P::Driver>,
    services: ServiceRegistry,
    events: UnboundedSender<DaemonEvent>,
    event_receiver: RefCell<Option<UnboundedReceiver<DaemonEvent>>>,
}

impl<P: Platform> Daemon<P> {
    /// A daemon on `platform` that stops after `idle_timeout` without connections and running tasks; `None` runs until
    /// `Shutdown`.
    #[must_use]
    pub fn new(platform: P, idle_timeout: Option<Duration>) -> Rc<Self> {
        let (events, event_receiver) = mpsc::unbounded();

        Rc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            platform,
            idle_timeout,
            connections: ConnectionTable::default(),
            tasks: TaskTable::default(),
            services: ServiceRegistry::default(),
            events,
            event_receiver: RefCell::new(Some(event_receiver)),
        })
    }

    #[must_use]
    pub const fn platform(&self) -> &P {
        &self.platform
    }

    /// Serves until `Shutdown` or the idle timeout, then stops accepting connections, serves the connections accepted
    /// until they close after an idle timeout, stops every task and ends.
    ///
    /// # Panics
    ///
    /// Panics when it runs twice.
    pub async fn run(&self) {
        let mut events = self
            .event_receiver
            .borrow_mut()
            .take()
            .expect("the daemon runs once");
        let end = self.serve(&mut events).await;

        self.platform.close_listener().await;

        if end == DaemonEnd::Idle {
            self.drain(&mut events).await;
        }

        self.stop_tasks().await;
        self.tasks.kill_all();
    }

    /// Handles events until the idle timeout or `Shutdown`.
    async fn serve(&self, events: &mut UnboundedReceiver<DaemonEvent>) -> DaemonEnd {
        loop {
            let is_idle = self.connections.is_empty() && !self.tasks.has_active_tasks();
            let event = match self.idle_timeout.filter(|_| is_idle) {
                Some(timeout) => {
                    let sleep = self.platform.scheduler().sleep(timeout);

                    match select(events.next(), pin!(sleep)).await {
                        Either::Left((event, _)) => event,
                        Either::Right(_) => return DaemonEnd::Idle,
                    }
                }
                None => events.next().await,
            };

            match event {
                Some(DaemonEvent::Activity) => {}
                Some(DaemonEvent::Shutdown) | None => return DaemonEnd::Shutdown,
            }
        }
    }

    /// Waits until no connection is open and no task runs, or until `Shutdown`.
    async fn drain(&self, events: &mut UnboundedReceiver<DaemonEvent>) {
        while !self.connections.is_empty() || self.tasks.has_active_tasks() {
            match events.next().await {
                Some(DaemonEvent::Activity) => {}
                Some(DaemonEvent::Shutdown) | None => return,
            }
        }
    }

    /// Requests every running task to stop, as `Stop` does, and waits until they ended.
    async fn stop_tasks(&self) {
        let Some(daemon) = self.this.upgrade() else {
            return;
        };

        for id in self.tasks.active_ids() {
            let _ = self.tasks.stop(&daemon, id, "the daemon stopped");
        }

        let _ = self.tasks.all_ends().await;
    }

    /// Attaches the daemon-protocol and daemon-host channels to a new client connection's `transport`.
    pub fn attach(self: &Rc<Self>, transport: Transport<P::Driver>) {
        let id = self.connections.reserve_id();
        let channel = Channel::<Server, _>::new(&transport, ChannelOptions::default());
        let host = Channel::<Host, _>::new(&transport, ChannelOptions::default());

        ConnectionHandler::new(Rc::downgrade(self), id).attach(&channel);
        HostHandler::new(Rc::downgrade(self), id).attach(&host);
        host.on_close({
            let daemon = Rc::downgrade(self);

            move |_| {
                if let Some(daemon) = daemon.upgrade() {
                    daemon.connections.remove_host(id);
                    daemon.notify_activity();
                }
            }
        });
        channel.on_close({
            let daemon = Rc::downgrade(self);

            move |_| {
                if let Some(daemon) = daemon.upgrade() {
                    daemon.close_connection(id);
                }
            }
        });
        self.connections.add(id, transport, channel, host);
        self.notify_activity();
    }

    /// The daemon's toolchain requests.
    const fn toolchains(&self) -> ToolchainService<'_, P> {
        ToolchainService::new(self)
    }

    /// The daemon's update requests.
    const fn updates(self: &Rc<Self>) -> UpdateService<'_, P> {
        UpdateService::new(self)
    }

    /// Starts the task of `message` for `connection`: first the services it uses, whose endpoints it appends to the
    /// program's arguments, and its toolchain when no installed version fits.
    async fn start_task(
        self: &Rc<Self>,
        connection: u64,
        mut message: Start<'static>,
    ) -> Result<TaskInfo, StartFailure> {
        RelayRequest(&message).check()?;

        let services = match self.services.start_for_task(self, &mut message).await {
            Ok(services) => services,
            Err((failure, services)) => {
                services.release(self);

                return Err(failure);
            }
        };

        match self
            .tasks
            .start_program(self, connection, message, &services.links)
            .await
        {
            Ok(info) => {
                self.services.assign(info.id, services);

                Ok(info)
            }
            Err(failure) => {
                services.release(self);

                Err(failure)
            }
        }
    }

    fn notify_activity(&self) {
        let _ = self.events.unbounded_send(DaemonEvent::Activity);
    }

    fn request_shutdown(&self) {
        let _ = self.events.unbounded_send(DaemonEvent::Shutdown);
    }

    /// Ends the non-detached task connection `id` controls and removes the connection.
    fn close_connection(&self, id: u64) {
        let Some(removal) = self.connections.remove(id) else {
            return;
        };

        if let Some(task) = removal.controlled_task
            && let Some(is_detached) = self.tasks.release_controller(task)
        {
            if !is_detached && let Some(daemon) = self.this.upgrade() {
                let _ = self
                    .tasks
                    .stop(&daemon, task, "its controlling connection closed");
            }

            self.publish(task);
        }

        self.notify_activity();
    }

    /// Sends the current state of `task` to every watching connection.
    fn publish(&self, task: u64) {
        let Some(overview) = self.tasks.info(task).map(|info| info.to_overview()) else {
            return;
        };

        for watcher in self.connections.watchers() {
            let _ = watcher.send(&TaskChange {
                task: overview.clone(),
            });
        }
    }

    /// Records the end of `task`'s program.
    fn finish(&self, task: u64, end: ProgramEnd) {
        let controller = self.tasks.finish(task, end, self.platform.now());

        if let Some(daemon) = self.this.upgrade() {
            self.services.finish_task(&daemon, task);
        }

        if let Some(controller) = controller {
            self.connections.release_task(controller, task);
        }

        self.publish(task);
        self.notify_activity();
    }
}
