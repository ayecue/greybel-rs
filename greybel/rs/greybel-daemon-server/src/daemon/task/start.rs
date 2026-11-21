use std::rc::{Rc, Weak};

use duplex_core::{Channel, ChannelOptions, Transport};
use futures_util::StreamExt as _;
use scheduler::Scheduler as _;

use super::super::bridge::ChannelBridge;
use super::super::platform::{ProgramInstance, ProgramLocation, ServiceLink, TextStream};
use super::super::{Daemon, Platform};
use super::report::TaskReportHandler;
use super::text_tail::TextTail;
use super::{TaskEntry, TaskReport};
use crate::protocol::server::{Start, StartFailure, Stdio, TaskInfo};
use crate::protocol::supervisor::{Supervisor, SupervisorRouter as _};

/// The start of a task's program for `connection`, connected to `services`; the connection controls it when the
/// message relays channels to `controller`.
pub(in crate::daemon) struct TaskStart<'a, P: Platform> {
    pub daemon: &'a Rc<Daemon<P>>,
    pub connection: u64,
    pub controller: Option<&'a Transport<P::Driver>>,
    pub message: Start<'static>,
    pub program: &'a ProgramLocation,
    pub services: &'a [ServiceLink],
}

impl<P: Platform> TaskStart<'_, P> {
    /// Launches the program, opens its task-protocol channel, relays its channels and records it in the daemon's
    /// tasks; returns its id.
    pub(in crate::daemon) fn run(self) -> Result<u64, StartFailure> {
        let Self {
            daemon,
            connection,
            controller,
            message,
            program,
            services,
        } = self;
        let description = message.task;
        let id = daemon.tasks.next_id();
        let ProgramInstance {
            pid,
            transport,
            mut text,
            end,
            kill,
        } = daemon
            .platform
            .launcher()
            .launch(id, program, &description, services)?;
        let scheduler = daemon.platform.scheduler();
        let reports = transport
            .as_ref()
            .filter(|_| description.stdio == Stdio::Protocol)
            .map(|transport| {
                let reports = Channel::<Supervisor, _>::new(transport, ChannelOptions::default());

                TaskReportHandler::new(Rc::downgrade(daemon), id).attach(&reports);

                reports
            });
        let bridge =
            transport.map(|transport| Rc::new(ChannelBridge::new(transport, &message.relays)));
        let controller =
            controller.filter(|_| bridge.as_ref().is_some_and(|bridge| !bridge.is_empty()));

        if let (Some(bridge), Some(transport)) = (&bridge, controller) {
            let bridge = Rc::clone(bridge);
            let transport = transport.clone();
            let relay_scheduler = scheduler.clone();

            scheduler.spawn(Box::pin(async move {
                bridge.attach(&transport, &relay_scheduler).await;
            }));
        }

        daemon.tasks.insert(TaskEntry {
            info: TaskInfo {
                id,
                description,
                start_time: daemon.platform.now(),
                end_time: None,
                end: None,
                pid,
                toolchain_version: program.toolchain_version.clone(),
                service: None,
                has_controller: controller.is_some(),
                progress: None,
                state: None,
                output: None,
                log: Vec::new(),
            },
            kill: Some(kill),
            bridge,
            controller: controller.map(|_| connection),
            termination: None,
            log: TextTail::new(TaskEntry::<P::Driver>::LOG_LINES),
            output: TextTail::new(TaskEntry::<P::Driver>::OUTPUT_LINES),
            reports,
            ready: None,
        });

        let weak = Rc::downgrade(daemon);

        scheduler.spawn(Box::pin({
            let weak = Weak::clone(&weak);

            async move {
                while let Some(line) = text.next().await {
                    let Some(daemon) = weak.upgrade() else {
                        return;
                    };

                    daemon.tasks.record(
                        id,
                        match line.stream {
                            TextStream::Log => TaskReport::Log(line.text),
                            TextStream::Output => TaskReport::OutputLine(line.text),
                        },
                    );
                    daemon.publish(id);
                }
            }
        }));
        scheduler.spawn(Box::pin(async move {
            let end = end.await;

            if let Some(daemon) = weak.upgrade() {
                daemon.finish(id, end);
            }
        }));

        Ok(id)
    }
}
