mod table;

use std::convert::Infallible;
use std::rc::Weak;

use duplex_core::{NextMessage, NextNotification, PendingConnection, Responder};
use duplex_scheduler::Scheduler as _;
pub(super) use table::ConnectionTable;

use super::{Daemon, Platform, ToolchainInstallMode};
use crate::protocol::server::{
    AccessRefusal, Attach, AttachFailure, ConnectService, Daemon as DaemonProtocol,
    DaemonCredentials, Describe, Detach, FindToolchain, List, OpenWorkspace, OpenWorkspaceRef,
    ProgramPath, RemoveToolchain, ServerRouter, Service, ServiceConnectionFailure, ServiceInfo,
    ServiceStopFailure, Start, StartFailure, Stop, StopService, TaskFailure, TaskInfo,
    TaskLookupFailure, TaskOverview, ToolchainFailure, ToolchainInfo, ToolchainLookupFailure,
    Toolchains, Watch, Workspace, Workspaces,
};

pub(super) struct ConnectionHandler<P: Platform> {
    daemon: Weak<Daemon<P>>,
    connection: u64,
}

impl<P: Platform> ConnectionHandler<P> {
    pub(super) const fn new(daemon: Weak<Daemon<P>>, connection: u64) -> Self {
        Self { daemon, connection }
    }
}

impl<P: Platform> ServerRouter for ConnectionHandler<P> {
    fn handle_connect(
        &self,
        credentials: DaemonCredentials,
        connection_request: PendingConnection<DaemonProtocol>,
    ) {
        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };

        if daemon
            .platform
            .connection_policy()
            .authorizes(&credentials.token)
        {
            connection_request.accept(daemon.platform.connection_policy().info());
        } else {
            connection_request.deny(AccessRefusal::InvalidToken);
        }
    }

    fn handle_stop_service(
        &self,
        message: StopService,
        responder: Responder<TaskInfo, ServiceStopFailure>,
        _next: NextMessage<StopService>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let key = message.key.into_owned();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon.services.stop(&daemon, &key).await {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_service(
        &self,
        message: Service,
        responder: Responder<ServiceInfo, StartFailure>,
        _next: NextMessage<Service>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;
            let key = message.key.into_owned();
            let task = message.task;

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .services
                    .acquire_for_connection(&daemon, connection, key, task)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_start(
        &self,
        message: Start,
        responder: Responder<TaskInfo, StartFailure>,
        _next: NextMessage<Start>,
    ) {
        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };

        let connection = self.connection;
        let message = Start {
            task: message.task,
            services: std::borrow::Cow::Owned(message.services.into_owned()),
            relays: std::borrow::Cow::Owned(message.relays.into_owned()),
        };

        daemon.platform.scheduler().spawn(Box::pin(async move {
            match daemon.start_task(connection, message).await {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }));
    }

    fn handle_attach(
        &self,
        message: Attach,
        responder: Responder<TaskInfo, AttachFailure>,
        _next: NextMessage<Attach>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon.tasks.attach(&daemon, connection, message.task).await {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_detach(
        &self,
        message: Detach,
        responder: Responder<TaskInfo, TaskFailure>,
        _next: NextMessage<Detach>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.release(&daemon, self.connection, message.task) {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }
    }

    fn handle_stop(
        &self,
        message: Stop,
        responder: Responder<TaskInfo, TaskFailure>,
        _next: NextMessage<Stop>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.stop_on_request(&daemon, message.task) {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }
    }

    fn handle_list(
        &self,
        _message: List,
        responder: Responder<Vec<TaskOverview>, Infallible>,
        _next: NextMessage<List>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            responder.respond(daemon.tasks.list());
        }
    }

    fn handle_describe(
        &self,
        message: Describe,
        responder: Responder<TaskInfo, TaskLookupFailure>,
        _next: NextMessage<Describe>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.find_info(message.task) {
                Some(info) => responder.respond(info),
                None => responder.fail(TaskLookupFailure::UnknownTask),
            }
        }
    }

    fn handle_watch(&self, _message: Watch, _next: NextNotification<Watch>) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.connections.watch(self.connection);
        }
    }

    fn handle_open_workspace(
        &self,
        message: OpenWorkspaceRef<'_>,
        _next: NextNotification<OpenWorkspace>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.connections.open_workspace(
                self.connection,
                Workspace {
                    folder: message.workspace.folder.to_string(),
                    name: message.workspace.name.to_string(),
                    client: message.workspace.client.to_string(),
                },
            );
        }
    }

    fn handle_workspaces(
        &self,
        _message: Workspaces,
        responder: Responder<Vec<Workspace>, Infallible>,
        _next: NextMessage<Workspaces>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            responder.respond(daemon.connections.workspaces());
        }
    }

    fn handle_toolchains(
        &self,
        _message: Toolchains,
        responder: Responder<Vec<ToolchainInfo>, Infallible>,
        _next: NextMessage<Toolchains>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.platform.scheduler().spawn(Box::pin(async move {
                responder.respond(daemon.create_toolchain_service().list().await)
            }));
        }
    }

    fn handle_program_path(
        &self,
        message: ProgramPath,
        responder: Responder<ToolchainInfo, ToolchainLookupFailure>,
        _next: NextMessage<ProgramPath>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let program = message.program.to_string();
            let toolchain = message.toolchain.clone();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .create_toolchain_service()
                    .resolve_program_path(&program, &toolchain, ToolchainInstallMode::Install)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_connect_service(
        &self,
        message: ConnectService,
        responder: Responder<ServiceInfo, ServiceConnectionFailure>,
        _next: NextMessage<ConnectService>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;
            let key = message.key.to_string();
            let relays = message.relays.to_vec();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .services
                    .connect(&daemon, connection, &key, &relays)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_find_toolchain(
        &self,
        message: FindToolchain,
        responder: Responder<ToolchainInfo, ToolchainLookupFailure>,
        _next: NextMessage<FindToolchain>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let program = message.program.to_string();
            let toolchain = message.toolchain.clone();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .create_toolchain_service()
                    .resolve_program_path(&program, &toolchain, ToolchainInstallMode::Lookup)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_remove_toolchain(
        &self,
        message: RemoveToolchain,
        responder: Responder<ToolchainInfo, ToolchainFailure>,
        _next: NextMessage<RemoveToolchain>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let version = message.version.to_string();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon.create_toolchain_service().remove(&version).await {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }
}
