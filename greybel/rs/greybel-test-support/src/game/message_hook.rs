use std::sync::Arc;

use duplex_core::{Channel, ChannelOptions, Message};
use duplex_driver_stream::StreamDriver;
use duplex_test_support::local::run_local;
use greyhack_message_hook_client::protocol::provider::{
    MessageHook, MessageHookNotification, StatusRpc,
};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::sync::oneshot;

pub type Reply = Box<dyn FnOnce(&Channel<MessageHook, StreamDriver>)>;

pub type Handler = Arc<dyn Fn(&MessageHookNotification) -> Vec<Reply> + Send + Sync>;

pub struct MockMessageHook {
    pub port: u16,
    pub messages: UnboundedReceiver<MessageHookNotification>,
    close: Option<oneshot::Receiver<()>>,
}

impl MockMessageHook {
    pub fn create_reply<M>(message: M) -> Reply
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

    pub async fn close_event(&mut self) {
        if let Some(close) = self.close.take() {
            let _ = close.await;
        }
    }

    #[must_use]
    pub fn with_status(
        plugin_version: &'static str,
        is_single_player: bool,
        close_after: Option<usize>,
    ) -> Self {
        Self::start(
            Arc::new(move |request| match request {
                MessageHookNotification::HealthCheckRpc(_) => vec![Self::create_reply(StatusRpc {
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
