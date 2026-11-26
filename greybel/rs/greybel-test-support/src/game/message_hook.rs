//! A mock message-hook plugin on a local TCP port.

use std::sync::Arc;

use duplex_core::{Channel, ChannelOptions, Message};
use duplex_driver_stdio::StreamDriver;
use duplex_test_support::local::run_local;
use greyhack_message_hook_client::protocol::provider::{
    MessageHook, MessageHookNotification, StatusRpc,
};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::sync::oneshot;

/// Closure that sends a mock-plugin message on the provider channel.
pub type Reply = Box<dyn FnOnce(&Channel<MessageHook, StreamDriver>)>;

/// Maps each received notification to mock-plugin replies.
pub type Handler = Arc<dyn Fn(&MessageHookNotification) -> Vec<Reply> + Send + Sync>;

/// A single-client mock plugin on its own thread: sends the handler's replies for every received message, forwards
/// received messages to `messages`, and closes after `close_after` messages or channel closure.
pub struct MockMessageHook {
    pub port: u16,
    pub messages: UnboundedReceiver<MessageHookNotification>,
    close: Option<oneshot::Receiver<()>>,
}

impl MockMessageHook {
    /// Wraps `message` as a mock-plugin reply closure.
    pub fn reply<M>(message: M) -> Reply
    where
        M: Message<Sender = MessageHook>
            + duplex_core::OutboundMessage<typecast_binary::Binary>
            + 'static,
    {
        Box::new(move |channel| {
            channel.send(&message).unwrap();
        })
    }

    #[must_use]
    pub fn start(handler: Handler, close_after: Option<usize>) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();

        listener.set_nonblocking(true).unwrap();

        let port = listener.local_addr().unwrap().port();
        let (sender, messages) = unbounded_channel();
        let (close_notifier, close) = oneshot::channel();

        std::thread::spawn(move || {
            run_local(async move {
                let listener = TcpListener::from_std(listener).unwrap();
                let (socket, _) = listener.accept().await.unwrap();
                let transport = StreamDriver::from_tcp(socket).unwrap();
                let channel = Channel::<MessageHook, StreamDriver>::new(
                    &transport,
                    ChannelOptions::default(),
                );
                let (close_sender, mut close_receiver) = unbounded_channel::<()>();
                let count = std::rc::Rc::new(std::cell::Cell::new(0));

                MessageHookNotification::attach(&channel, {
                    let channel = channel.clone();

                    move |request| {
                        for reply in handler(&request) {
                            reply(&channel);
                        }

                        let _ = sender.send(request);

                        count.set(count.get() + 1);
                        if close_after == Some(count.get()) {
                            let _ = close_sender.send(());
                        }
                    }
                });

                tokio::select! {
                    _ = close_receiver.recv() => {}
                    _ = channel.close_event() => {}
                }
            });

            let _ = close_notifier.send(());
        });

        Self {
            port,
            messages,
            close: Some(close),
        }
    }

    /// Completes once the plugin closed its connection and its socket.
    pub async fn close_event(&mut self) {
        if let Some(close) = self.close.take() {
            let _ = close.await;
        }
    }

    /// Starts a mock plugin that responds to health checks with `plugin_version` and `is_single_player`, and to
    /// nothing else.
    #[must_use]
    pub fn with_status(
        plugin_version: &'static str,
        is_single_player: bool,
        close_after: Option<usize>,
    ) -> Self {
        Self::start(
            Arc::new(move |request| match request {
                MessageHookNotification::HealthCheckRpc(_) => vec![Self::reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player,
                    plugin_version: plugin_version.into(),
                    game_version: "0.9".into(),
                })],
                _ => Vec::new(),
            }),
            close_after,
        )
    }
}
