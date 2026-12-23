use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, Driver, ErrorCode, Transport};
use duplex_driver_stream::StreamDriver;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::LocalSet;

use super::hub::Hub;
use super::{ClientError, ClientOptions};
use crate::protocol::GreybelNotification;
use crate::protocol::greyhack::Greybel;

pub(crate) type SendOperation =
    Box<dyn FnOnce(&Channel<Greybel, StreamDriver>) -> Result<(), duplex_core::Error> + Send>;

/// A hook that stops reading must not block shutdown.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);
const FLUSH_INTERVAL: Duration = Duration::from_millis(1);

type Delivery = (SendOperation, oneshot::Sender<Result<(), ClientError>>);

#[derive(Debug)]
pub(crate) struct Connection {
    requests: mpsc::UnboundedSender<Delivery>,
    completion: oneshot::Receiver<()>,
}

impl Connection {
    pub(crate) async fn connect(
        options: &ClientOptions,
        hub: Arc<Hub>,
    ) -> Result<Self, ClientError> {
        let (ready, acknowledgement) = oneshot::channel();
        let (requests, deliveries) = mpsc::unbounded_channel();
        let (completion_sender, completion) = oneshot::channel();
        let options = options.clone();

        thread::Builder::new()
            .name("greyhack message hook".to_owned())
            .spawn(move || {
                let _completion_sender = completion_sender;
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready.send(Err(ClientError::Io(error)));

                        hub.close(None);

                        return;
                    }
                };

                let reason = LocalSet::new()
                    .block_on(&runtime, run(options, Arc::clone(&hub), deliveries, ready));

                hub.close(reason);
            })?;
        acknowledgement
            .await
            .map_err(|_| ClientError::Disconnect)??;

        Ok(Self {
            requests,
            completion,
        })
    }

    pub(crate) async fn close(self) {
        drop(self.requests);

        let _ = self.completion.await;
    }

    pub(crate) async fn send(&self, outbound: SendOperation) -> Result<(), ClientError> {
        let (reply, outcome) = oneshot::channel();

        self.requests
            .send((outbound, reply))
            .map_err(|_| ClientError::Disconnect)?;

        outcome.await.map_err(|_| ClientError::Disconnect)?
    }
}

/// Dropping the transport discards what its driver has not written yet.
async fn flush(transport: &Transport<StreamDriver>) {
    let _ = tokio::time::timeout(FLUSH_TIMEOUT, async {
        loop {
            // The channel passes messages to the driver in a deferred task.
            tokio::time::sleep(FLUSH_INTERVAL).await;

            if transport.driver().queued_bytes() == 0 {
                break;
            }
        }
    })
    .await;
}

async fn connect(options: &ClientOptions) -> Result<TcpStream, ClientError> {
    let addr = format!("{}:{}", options.host, options.port);
    let attempts = options.connect_attempts.max(1);
    let mut attempt = 1;

    loop {
        match TcpStream::connect(&addr).await {
            Ok(stream) => return Ok(stream),
            Err(source) if attempt >= attempts => {
                return Err(ClientError::Connect {
                    addr,
                    attempts,
                    source,
                });
            }
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(options.retry_delay).await;
            }
        }
    }
}

async fn run(
    options: ClientOptions,
    hub: Arc<Hub>,
    mut deliveries: mpsc::UnboundedReceiver<Delivery>,
    ready: oneshot::Sender<Result<(), ClientError>>,
) -> Option<ErrorCode> {
    let transport = match connect(&options)
        .await
        .and_then(|stream| Ok(StreamDriver::from_tcp(stream)?))
    {
        Ok(transport) => transport,
        Err(error) => {
            let _ = ready.send(Err(error));

            return None;
        }
    };
    let channel = Channel::<Greybel, StreamDriver>::new(&transport, ChannelOptions::default());

    GreybelNotification::attach(&channel, move |notification| hub.dispatch(&notification));

    let ready = Rc::new(RefCell::new(Some(ready)));

    channel.subscribe_ack({
        let ready = Rc::clone(&ready);

        move |_| {
            if let Some(ready) = ready.borrow_mut().take() {
                let _ = ready.send(Ok(()));
            }
        }
    });
    channel.subscribe_failure({
        let ready = Rc::clone(&ready);

        move |failure| {
            if let Some(ready) = ready.borrow_mut().take() {
                let _ = ready.send(Err(ClientError::Refusal(failure.reason())));
            }
        }
    });
    loop {
        tokio::select! {
            item = deliveries.recv() => match item {
                Some((outbound, reply)) => {
                    let _ = reply.send(outbound(&channel).map_err(ClientError::from));
                }
                None => {
                    // The .NET message hook discards notifications received in the same batch as the close.
                    flush(&transport).await;
                    channel.close(ErrorCode::ClosedChannel);
                    flush(&transport).await;
                    break;
                }
            },
            _ = channel.close_event() => break,
        }
    }

    if let Some(ready) = ready.borrow_mut().take() {
        let _ = ready.send(Err(ClientError::Disconnect));
    }

    channel.close_reason()
}
