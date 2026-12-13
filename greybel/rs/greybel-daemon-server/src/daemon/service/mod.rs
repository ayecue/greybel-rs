mod table;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::Clock as _;
use futures_util::future::{Either, select};
use table::{ServiceClaim, ServiceTable};

use super::bridge::ChannelBridge;
use super::platform::ServiceLink;
use super::task::{RelayRequest, TaskStart};
use super::{Daemon, Platform};
use crate::protocol::server::{
    RelayChannel, ServiceConnectionFailure, ServiceInfo, ServiceScope, ServiceStopFailure, Start,
    StartFailure, Stdio, TaskDescription, TaskInfo,
};

#[derive(Default)]
pub(super) struct ServiceRegistry {
    table: ServiceTable,
    task_services: RefCell<BTreeMap<u64, TaskServiceBinding>>,
}

#[derive(Default)]
pub(super) struct TaskServiceBinding {
    pub(super) links: Vec<ServiceLink>,
    exclusive_tasks: Vec<u64>,
    shared_tasks: Vec<u64>,
}

impl TaskServiceBinding {
    pub(super) fn release<P: Platform>(&self, daemon: &Rc<Daemon<P>>) {
        ServiceRegistry::stop_tasks(daemon, &self.exclusive_tasks, "its task ended");

        for &task in &self.shared_tasks {
            daemon.tasks.release_service(task);
        }
    }
}

impl ServiceRegistry {
    const START_TIMEOUT: Duration = Duration::from_secs(60);

    async fn acquire<P: Platform>(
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

    pub(super) async fn start_for_task<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        message: &mut Start<'static>,
    ) -> Result<TaskServiceBinding, (StartFailure, TaskServiceBinding)> {
        let mut services = TaskServiceBinding::default();

        for service in message.services.to_vec() {
            let start_result = match service.scope {
                ServiceScope::Shared => self
                    .acquire_for_task(daemon, service.key, service.task)
                    .await
                    .map(|(info, is_retained)| {
                        if is_retained {
                            services.shared_tasks.push(info.task);
                        }

                        info
                    }),
                ServiceScope::Task => self
                    .start(daemon, &service.key, service.task)
                    .await
                    .inspect(|info| services.exclusive_tasks.push(info.task)),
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

    pub(super) fn assign(&self, task: u64, services: TaskServiceBinding) {
        self.task_services.borrow_mut().insert(task, services);
    }

    pub(super) fn finish_task<P: Platform>(&self, daemon: &Rc<Daemon<P>>, task: u64) {
        self.table.remove_task_service(task);

        let services = self.task_services.borrow_mut().remove(&task);

        if let Some(services) = services {
            services.release(daemon);
        }
    }

    pub(super) fn remove_task_service(&self, task: u64) {
        self.table.remove_task_service(task);
    }

    pub(super) async fn stop<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &str,
    ) -> Result<TaskInfo, ServiceStopFailure> {
        let info = self
            .table
            .find_active_service(key)
            .ok_or(ServiceStopFailure::UnknownService)?;
        let end = daemon.tasks.create_end_event(info.task);

        Self::stop_tasks(daemon, &[info.task], "it was stopped");
        self.table.remove_task_service(info.task);

        // Wait for program exit so file locks are released before reporting the stop.
        let _ = end.await;

        daemon
            .tasks
            .find_info(info.task)
            .ok_or(ServiceStopFailure::UnknownService)
    }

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
            .find_active_service(key)
            .ok_or(ServiceConnectionFailure::UnknownService)?;
        let service = daemon
            .platform
            .launcher()
            .connect_service(info.task, info.endpoint.as_deref())
            .await
            .map_err(|message| ServiceConnectionFailure::Connection { message })?;
        let client = daemon
            .connections
            .find_transport(connection)
            .ok_or_else(|| ServiceConnectionFailure::Connection {
                message: "the connection closed".to_owned(),
            })?;
        let bridge = Rc::new(ChannelBridge::new(service, relays));

        bridge.attach(&client, &daemon.platform.scheduler()).await;
        daemon.connections.add_service_bridge(connection, bridge);

        if let Some(task) = daemon.connections.take_service_retention(connection, key) {
            daemon.tasks.release_service(task);
        }

        Ok(info)
    }

    /// The retention expires on `ConnectService` or connection closure, so a world reset can connect before the idle
    /// timeout.
    pub(super) async fn acquire_for_connection<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        key: String,
        task: TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        let (info, is_retained) = self.acquire_for_task(daemon, key.clone(), task).await?;

        if is_retained
            && !daemon
                .connections
                .add_service_retention(connection, &key, info.task)
        {
            daemon.tasks.release_service(info.task);
        }

        Ok(info)
    }

    async fn acquire_for_task<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: String,
        task: TaskDescription,
    ) -> Result<(ServiceInfo, bool), StartFailure> {
        loop {
            let info = self.acquire(daemon, key.clone(), task.clone()).await?;

            match daemon.tasks.retain_service(info.task).await {
                Some(true) => return Ok((info, true)),
                Some(false) => {
                    let _ = daemon.tasks.create_end_event(info.task).await;
                }
                None => return Ok((info, false)),
            }
        }
    }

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
        let ready_receiver = daemon.tasks.create_ready_receiver(id, key);
        let sleep = daemon.platform.scheduler().sleep(Self::START_TIMEOUT);

        daemon.publish(id);
        daemon.notify_activity();

        match select(ready_receiver, pin!(sleep)).await {
            Either::Left((Ok(endpoint), _)) => Ok(ServiceInfo { task: id, endpoint }),
            Either::Left((Err(_), _)) => Err(StartFailure::Service {
                message: format!(
                    "it ended before it was ready{}",
                    daemon.tasks.format_log_text(id)
                ),
            }),
            Either::Right(_) => {
                let _ = daemon
                    .tasks
                    .stop(daemon, id, "it wasn't ready within the start timeout");

                Err(StartFailure::Service {
                    message: format!(
                        "it wasn't ready within {} seconds{}",
                        Self::START_TIMEOUT.as_secs(),
                        daemon.tasks.format_log_text(id)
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
