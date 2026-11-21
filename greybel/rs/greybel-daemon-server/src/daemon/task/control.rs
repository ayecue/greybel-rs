//! The requests of connections that start, attach to, detach from and stop tasks.

use std::rc::Rc;

use duplex_core::Driver;

use super::super::platform::ServiceLink;
use super::super::{Daemon, Platform};
use super::{TaskStart, TaskTable};
use crate::protocol::server::{AttachFailure, Start, StartFailure, TaskFailure, TaskInfo};

impl<D: Driver> TaskTable<D> {
    /// Starts the program of `message` for `connection`, connected to the services of `links`; the connection
    /// controls it when the message relays channels.
    pub(in crate::daemon) async fn start_program<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        message: Start<'static>,
        links: &[ServiceLink],
    ) -> Result<TaskInfo, StartFailure> {
        let program = daemon.platform.launcher().locate(&message.task).await?;
        let has_toolchain = program.toolchain_version.is_some();

        if !message.relays.is_empty()
            && let Some(task) = daemon.connections.controlled_task(connection)
        {
            return Err(StartFailure::RelayInUse { task });
        }

        let controller = daemon.connections.transport(connection);
        let id = TaskStart {
            daemon,
            connection,
            controller: controller.as_ref(),
            message,
            program: &program,
            services: links,
        }
        .run()?;

        if has_toolchain {
            daemon.toolchains().prune().await;
        }

        if self.controller(id) == Some(connection) {
            daemon.connections.set_controlled_task(connection, Some(id));
        }

        daemon.publish(id);
        daemon.notify_activity();

        self.info(id).ok_or(StartFailure::Spawn {
            message: "the task ended at once".to_owned(),
        })
    }

    /// Makes `connection` control task `task` and carry its channels.
    pub(in crate::daemon) async fn attach<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        task: u64,
    ) -> Result<TaskInfo, AttachFailure> {
        let transport = daemon
            .connections
            .transport(connection)
            .ok_or(AttachFailure::UnknownTask)?;

        if let Some(other) = daemon
            .connections
            .controlled_task(connection)
            .filter(|other| *other != task)
        {
            return Err(AttachFailure::RelayInUse { task: other });
        }

        let (previous, bridge) = self.claim(task, connection)?;

        if let Some(previous) = previous {
            daemon.connections.set_controlled_task(previous, None);
        }

        daemon
            .connections
            .set_controlled_task(connection, Some(task));
        bridge
            .attach(&transport, &daemon.platform.scheduler())
            .await;
        daemon.publish(task);

        self.info(task).ok_or(AttachFailure::Inactive)
    }

    /// Detaches task `task`, which `connection` controls; it continues to run without a controller.
    pub(in crate::daemon) fn release<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        task: u64,
    ) -> Result<TaskInfo, TaskFailure> {
        self.detach(task, connection)?;
        daemon.connections.set_controlled_task(connection, None);
        daemon.publish(task);

        self.info(task).ok_or(TaskFailure::Inactive)
    }

    /// Stops `task` on request; a stopped service is no longer given to requests, which start it again.
    pub(in crate::daemon) fn stop_on_request<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        task: u64,
    ) -> Result<TaskInfo, TaskFailure> {
        self.stop(daemon, task, "it was stopped")?;
        daemon.services.forget_task(task);

        self.info(task).ok_or(TaskFailure::Inactive)
    }
}
