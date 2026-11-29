use std::cell::RefCell;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions, Driver, NextNotification, Transport};
use futures_channel::oneshot;
use greybel_daemon_server::TASK_VARIABLE;
use greybel_daemon_server::protocol::program::{
    Log, Output, Program, ProgramRouter, Progress, Ready, State, Stop,
};

pub struct TaskReporter<D: Driver> {
    channel: Option<Channel<Program, D>>,
    stop: Rc<RefCell<Option<oneshot::Receiver<()>>>>,
}

/// Signals a stop request once: the daemon's `Stop`, or the end of the connection to the daemon, since no task runs
/// without its supervisor.
#[derive(Clone)]
struct StopSignal(Rc<RefCell<Option<oneshot::Sender<()>>>>);

impl StopSignal {
    fn send(&self) {
        if let Some(stop) = self.0.borrow_mut().take() {
            let _ = stop.send(());
        }
    }
}

struct StopHandler(StopSignal);

impl ProgramRouter for StopHandler {
    fn handle_stop(&self, _message: Stop, _next: NextNotification<Stop>) {
        self.0.send();
    }
}

impl<D: Driver> TaskReporter<D> {
    #[must_use]
    pub fn from_env(transport: &Transport<D>) -> Self {
        if Self::has_supervisor() {
            Self::open(transport)
        } else {
            Self::without_daemon()
        }
    }

    #[must_use]
    pub fn has_supervisor() -> bool {
        std::env::var_os(TASK_VARIABLE).is_some()
    }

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

    #[must_use]
    pub fn open(transport: &Transport<D>) -> Self {
        let (sender, stop) = oneshot::channel();
        let signal = StopSignal(Rc::new(RefCell::new(Some(sender))));
        let channel = Channel::<Program, _>::open(transport, ChannelOptions::default(), &()).ok();

        if let Some(channel) = &channel {
            StopHandler(signal.clone()).attach(channel);
            channel.subscribe_close(move |_| signal.send());
        }

        Self {
            channel,
            stop: Rc::new(RefCell::new(Some(stop))),
        }
    }

    #[must_use]
    pub fn without_daemon() -> Self {
        Self {
            channel: None,
            stop: Rc::new(RefCell::new(None)),
        }
    }

    #[must_use]
    pub const fn has_channel(&self) -> bool {
        self.channel.is_some()
    }

    pub fn report_progress(&self, text: &str, items: Option<(u64, u64)>) {
        self.send(&Progress {
            text: text.into(),
            current: items.map(|(current, _)| current),
            total: items.map(|(_, total)| total),
        });
    }

    pub fn report_state(&self, text: &str) {
        self.send(&State { text: text.into() });
    }

    pub fn report_output(&self, text: &str) {
        self.send(&Output { text: text.into() });
    }

    pub fn report_log(&self, text: &str) {
        self.send(&Log { text: text.into() });
    }

    pub fn report_ready(&self, endpoint: Option<&str>) {
        self.send(&Ready {
            endpoint: endpoint.map(Into::into),
        });
    }

    pub async fn await_stop_request(&self) {
        let stop = self.stop.borrow_mut().take();

        let has_stop_request = match stop {
            Some(stop) => stop.await.is_ok(),
            None => false,
        };

        if !has_stop_request {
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

#[cfg(test)]
#[path = "tests/reporter.rs"]
mod tests;
