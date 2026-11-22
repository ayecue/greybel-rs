use std::io;
use std::rc::Rc;

use duplex_driver_stdio::StreamDriver;
use futures_channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures_channel::oneshot;
use futures_util::StreamExt as _;
use tokio::net::TcpListener;

use super::daemon::NativeDaemon;
use crate::Daemon;

/// A request to the daemon's accept loop.
enum PortRequest {
    /// Closes the listener, so the daemon replacing this one can bind the port.
    Release(oneshot::Sender<()>),
    /// Binds the port again after the replacing daemon didn't start.
    Bind(oneshot::Sender<io::Result<()>>),
}

/// The daemon's loopback port: its accept loop passes connections to the daemon until an update releases the port.
pub(super) struct PortListener {
    requests: UnboundedSender<PortRequest>,
}

/// The accept loop of a [`PortListener`].
pub(super) struct AcceptLoop {
    listener: TcpListener,
    port: u16,
    requests: UnboundedReceiver<PortRequest>,
}

impl PortListener {
    /// The listener of the bound `listener` on `port`, and its accept loop.
    pub(super) fn new(listener: TcpListener, port: u16) -> (Self, AcceptLoop) {
        let (requests, receiver) = mpsc::unbounded();

        (
            Self { requests },
            AcceptLoop {
                listener,
                port,
                requests: receiver,
            },
        )
    }

    /// Closes the listener and resolves once the port is free.
    pub(super) async fn release(&self) {
        let (sender, receiver) = oneshot::channel();

        if self
            .requests
            .unbounded_send(PortRequest::Release(sender))
            .is_ok()
        {
            let _ = receiver.await;
        }
    }

    /// Binds the port again after [`Self::release`].
    pub(super) async fn bind(&self) -> io::Result<()> {
        let (sender, receiver) = oneshot::channel();

        self.requests
            .unbounded_send(PortRequest::Bind(sender))
            .map_err(|_| io::Error::other("the daemon's accept loop ended"))?;

        receiver
            .await
            .unwrap_or_else(|_| Err(io::Error::other("the daemon's accept loop ended")))
    }
}

impl AcceptLoop {
    /// The pause after a failed accept, such as when the process has no file descriptor left, so the loop yields.
    const ACCEPT_RETRY: std::time::Duration = std::time::Duration::from_millis(100);

    /// Passes each connection to `daemon` and handles the requests of its [`PortListener`]; ends when the port can't
    /// be bound again.
    pub(super) async fn run(mut self, daemon: Rc<Daemon<NativeDaemon>>) {
        let mut listener = Some(self.listener);

        loop {
            let Some(active) = &listener else {
                match self.requests.next().await {
                    Some(PortRequest::Bind(reply)) => {
                        match TcpListener::bind(("127.0.0.1", self.port)).await {
                            Ok(bound) => {
                                listener = Some(bound);

                                let _ = reply.send(Ok(()));
                            }
                            Err(error) => {
                                let _ = reply.send(Err(error));

                                return;
                            }
                        }
                    }
                    Some(PortRequest::Release(reply)) => {
                        let _ = reply.send(());
                    }
                    None => return,
                }

                continue;
            };

            tokio::select! {
                accepted = active.accept() => match accepted {
                    Ok((stream, _)) => {
                        if let Ok(transport) = StreamDriver::from_tcp(stream) {
                            daemon.attach(transport);
                        }
                    }
                    Err(_) => tokio::time::sleep(Self::ACCEPT_RETRY).await,
                },
                request = self.requests.next() => match request {
                    Some(PortRequest::Release(reply)) => {
                        listener = None;

                        let _ = reply.send(());
                    }
                    Some(PortRequest::Bind(reply)) => {
                        let _ = reply.send(Ok(()));
                    }
                    None => return,
                },
            }
        }
    }
}
