//! The daemon's services: programs that tasks connect to, started once per key and shared, or started for one task
//! alone and stopped with it.

mod table;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use futures_util::future::{Either, select};
use scheduler::Clock as _;
use table::{ServiceClaim, ServiceTable};

use super::bridge::ChannelBridge;
use super::platform::ServiceLink;
use super::task::{RelayRequest, TaskStart};
use super::{Daemon, Platform};
use crate::protocol::server::{
    RelayChannel, ServiceConnectionFailure, ServiceInfo, ServiceScope, ServiceStopFailure, Start,
    StartFailure, Stdio, TaskDescription, TaskInfo,
};

/// The services by key, and the services that belong to a task alone.
#[derive(Default)]
pub(super) struct ServiceRegistry {
    table: ServiceTable,
    /// The services that belong to a task alone, by the task's id.
    task_services: RefCell<BTreeMap<u64, Vec<u64>>>,
}

/// The services a task's program connects to: their links, and the ones that belong to the task alone.
#[derive(Default)]
pub(super) struct TaskServiceBinding {
    pub(super) links: Vec<ServiceLink>,
    /// The tasks of the services that end with the task.
    exclusive: Vec<u64>,
}

impl TaskServiceBinding {
    /// Stops the services that belong to the task alone, for a task that didn't start.
    pub(super) fn release<P: Platform>(&self, daemon: &Rc<Daemon<P>>) {
        ServiceRegistry::stop_tasks(daemon, &self.exclusive, "its task ended");
    }
}

impl ServiceRegistry {
    /// Time a service's program has to report `Ready`, such as a world server generating its world.
    const START_TIMEOUT: Duration = Duration::from_secs(60);

    /// The service `key`, started with `task` unless it runs or another request starts it.
    pub(super) async fn service<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: String,
        task: TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        match self.table.claim(&key) {
            ServiceClaim::Active(info) => return Ok(info),
            ServiceClaim::Wait(start) => {
                return start.await.unwrap_or_else(|_| {
                    Err(StartFailure::Service {
                        message: "the daemon stopped".to_owned(),
                    })
                });
            }
            ServiceClaim::Start => {}
        }

        let result = self.start(daemon, &key, task).await;

        self.table.settle(&key, &result);

        result
    }

    /// Starts or reuses the services of `message`, appending their endpoints to the program's arguments.
    pub(super) async fn start_for_task<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        message: &mut Start<'static>,
    ) -> Result<TaskServiceBinding, (StartFailure, TaskServiceBinding)> {
        let mut services = TaskServiceBinding::default();

        for service in message.services.to_vec() {
            let start_result = match service.scope {
                ServiceScope::Shared => self.service(daemon, service.key, service.task).await,
                ServiceScope::Task => self
                    .start(daemon, &service.key, service.task)
                    .await
                    .inspect(|info| services.exclusive.push(info.task)),
            };
            let info = match start_result {
                Ok(info) => info,
                Err(failure) => return Err((failure, services)),
            };

            if let (Some(argument), Some(endpoint)) = (&service.endpoint_argument, &info.endpoint) {
                message
                    .task
                    .arguments
                    .extend([argument.clone(), endpoint.trim().to_owned()]);
            }

            services.links.push(ServiceLink {
                service: info.task,
                channel: service.channel,
            });
        }

        Ok(services)
    }

    /// Records that the services `services` owns end with task `task`.
    pub(super) fn assign(&self, task: u64, services: TaskServiceBinding) {
        self.task_services
            .borrow_mut()
            .insert(task, services.exclusive);
    }

    /// Forgets task `task` as a service and stops the services that belonged to it alone, once it ended.
    pub(super) fn finish_task<P: Platform>(&self, daemon: &Rc<Daemon<P>>, task: u64) {
        self.table.remove_task_service(task);

        let exclusive = self.task_services.borrow_mut().remove(&task);

        if let Some(exclusive) = exclusive {
            Self::stop_tasks(daemon, &exclusive, "its task ended");
        }
    }

    /// Forgets the service whose task `task` was stopped, so the next request starts it again.
    pub(super) fn forget_task(&self, task: u64) {
        self.table.remove_task_service(task);
    }

    /// Stops the running service `key`; the next request for it starts it again.
    pub(super) fn stop<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &str,
    ) -> Result<TaskInfo, ServiceStopFailure> {
        let info = self
            .table
            .active(key)
            .ok_or(ServiceStopFailure::UnknownService)?;

        Self::stop_tasks(daemon, &[info.task], "it was stopped");
        self.table.remove_task_service(info.task);

        daemon
            .tasks
            .info(info.task)
            .ok_or(ServiceStopFailure::UnknownService)
    }

    /// Relays the channels `relays` of connection `connection` to the running service `key`.
    pub(super) async fn connect<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        key: &str,
        relays: &[RelayChannel],
    ) -> Result<ServiceInfo, ServiceConnectionFailure> {
        if !RelayRequest::has_distinct_channels(relays) {
            return Err(ServiceConnectionFailure::ReservedChannel);
        }

        let info = self
            .table
            .active(key)
            .ok_or(ServiceConnectionFailure::UnknownService)?;
        let service = daemon
            .platform
            .launcher()
            .connect_service(info.task, info.endpoint.as_deref())
            .await
            .map_err(|message| ServiceConnectionFailure::Connection { message })?;
        let client = daemon.connections.transport(connection).ok_or_else(|| {
            ServiceConnectionFailure::Connection {
                message: "the connection closed".to_owned(),
            }
        })?;
        let bridge = Rc::new(ChannelBridge::new(service, relays));

        bridge.attach(&client, &daemon.platform.scheduler()).await;
        daemon.connections.add_service_bridge(connection, bridge);

        Ok(info)
    }

    /// Starts the program of `task` as the detached service `key` and waits until it reports `Ready`.
    async fn start<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &str,
        mut task: TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        task.detached = true;
        task.stdio = Stdio::Protocol;

        let program = daemon.platform.launcher().locate(&task).await?;
        let message = Start {
            task,
            services: std::borrow::Cow::Owned(Vec::new()),
            relays: std::borrow::Cow::Owned(Vec::new()),
        };
        let id = TaskStart {
            daemon,
            connection: 0,
            controller: None,
            message,
            program: &program,
            services: &[],
        }
        .run()?;
        let ready = daemon.tasks.ready_receiver(id, key);
        let sleep = daemon.platform.scheduler().sleep(Self::START_TIMEOUT);

        daemon.publish(id);
        daemon.notify_activity();

        match select(ready, pin!(sleep)).await {
            Either::Left((Ok(endpoint), _)) => Ok(ServiceInfo { task: id, endpoint }),
            Either::Left((Err(_), _)) => Err(StartFailure::Service {
                message: format!("it ended before it was ready{}", daemon.tasks.log_text(id)),
            }),
            Either::Right(_) => {
                let _ = daemon.tasks.stop(daemon, id, "it wasn't ready in time");

                Err(StartFailure::Service {
                    message: format!(
                        "it wasn't ready within {} seconds{}",
                        Self::START_TIMEOUT.as_secs(),
                        daemon.tasks.log_text(id)
                    ),
                })
            }
        }
    }

    fn stop_tasks<P: Platform>(daemon: &Rc<Daemon<P>>, tasks: &[u64], reason: &str) {
        for &task in tasks {
            let _ = daemon.tasks.stop(daemon, task, reason);

            daemon.publish(task);
        }
    }
}
