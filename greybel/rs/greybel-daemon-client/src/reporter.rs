use std::cell::RefCell;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions, Driver, NextNotification, Transport};
use futures_channel::oneshot;
use greybel_daemon_server::TASK_VARIABLE;
use greybel_daemon_server::protocol::program::{
    Log, Output, Program, ProgramRouter, Progress, Ready, State, Stop,
};

/// Reports a supervised program's progress, state, output and logs over the task protocol on its transport. Report
/// methods are no-ops for an unsupervised program.
pub struct TaskReporter<D: Driver> {
    channel: Option<Channel<Program, D>>,
    stop: Rc<RefCell<Option<oneshot::Receiver<()>>>>,
}

/// Records the daemon's `Stop` request.
struct StopHandler(RefCell<Option<oneshot::Sender<()>>>);

impl ProgramRouter for StopHandler {
    fn on_stop(&self, _message: Stop, _next: NextNotification<Stop>) {
        if let Some(stop) = self.0.borrow_mut().take() {
            let _ = stop.send(());
        }
    }
}

impl<D: Driver> TaskReporter<D> {
    /// Reports over `transport`, the standard input and output of a process the daemon started with `GREYBEL_TASK`;
    /// without the variable the program isn't supervised.
    #[must_use]
    pub fn from_env(transport: &Transport<D>) -> Self {
        if Self::has_supervisor() {
            Self::open(transport)
        } else {
            Self::without_daemon()
        }
    }

    /// Whether the daemon started this process, so it reports over its standard input and output.
    #[must_use]
    pub fn has_supervisor() -> bool {
        std::env::var_os(TASK_VARIABLE).is_some()
    }

    /// Reports over `transport`, the web worker's own port, when `parameters` contains `task` from the web daemon;
    /// otherwise the program is unsupervised.
    #[cfg(feature = "web")]
    #[must_use]
    pub fn from_parameters(
        parameters: &crate::WorkerParameterTable,
        transport: &Transport<D>,
    ) -> Self {
        if parameters.task().is_some() {
            Self::open(transport)
        } else {
            Self::without_daemon()
        }
    }

    /// Reports over `transport`, a connection to the daemon that started the program, such as a web worker's.
    #[must_use]
    pub fn open(transport: &Transport<D>) -> Self {
        let (sender, stop) = oneshot::channel();
        let channel = Channel::<Program, _>::open(transport, ChannelOptions::default(), &()).ok();

        if let Some(channel) = &channel {
            StopHandler(RefCell::new(Some(sender))).attach(channel);
        }

        Self {
            channel,
            stop: Rc::new(RefCell::new(Some(stop))),
        }
    }

    /// A reporter that discards all reports.
    #[must_use]
    pub fn without_daemon() -> Self {
        Self {
            channel: None,
            stop: Rc::new(RefCell::new(None)),
        }
    }

    /// Whether the program runs as a task of the daemon.
    #[must_use]
    pub const fn is_supervised(&self) -> bool {
        self.channel.is_some()
    }

    /// Replaces the task's progress with `text`, and the current item of `total` when the stage has items.
    pub fn progress(&self, text: &str, items: Option<(u64, u64)>) {
        self.send(&Progress {
            text: text.into(),
            current: items.map(|(current, _)| current),
            total: items.map(|(_, total)| total),
        });
    }

    /// Replaces the task's state line.
    pub fn state(&self, text: &str) {
        self.send(&State { text: text.into() });
    }

    /// Replaces the task's latest output, such as the end of its terminal.
    pub fn output(&self, text: &str) {
        self.send(&Output { text: text.into() });
    }

    /// Adds a line to the task's log.
    pub fn log(&self, text: &str) {
        self.send(&Log { text: text.into() });
    }

    /// Reports that the program's service accepts connections at `endpoint`, or through daemon-provided connections
    /// when `endpoint` is `None`.
    pub fn ready(&self, endpoint: Option<&str>) {
        self.send(&Ready {
            endpoint: endpoint.map(Into::into),
        });
    }

    /// Ends when the daemon requests the program to stop; never for an unsupervised program, and only for the first
    /// caller.
    pub async fn stop_request(&self) {
        let stop = self.stop.borrow_mut().take();

        let is_requested = match stop {
            Some(stop) => stop.await.is_ok(),
            None => false,
        };

        if !is_requested {
            std::future::pending::<()>().await;
        }
    }

    fn send<M>(&self, message: &M)
    where
        M: duplex_core::Message<Sender = Program>
            + duplex_core::OutboundMessage<typecast_binary::Binary>,
    {
        if let Some(channel) = &self.channel {
            let _ = channel.send(message);
        }
    }
}
