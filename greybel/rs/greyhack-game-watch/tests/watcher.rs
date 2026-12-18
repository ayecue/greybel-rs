use std::time::Duration;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use greyhack_game_watch::WatchServer;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::bindings::game_watch_client::{
    Editor, EditorChannel, EditorNotification, GameState, WatchGame,
};

pub struct Watcher {
    channel: Channel<Editor, StreamDriver>,
    changes: UnboundedReceiver<GameState>,
}

impl Watcher {
    const CHANGE_TIMEOUT: Duration = Duration::from_secs(10);

    pub async fn connect(endpoint: &str) -> Self {
        let stream = TcpStream::connect(endpoint).await.expect("a connection");
        let transport = StreamDriver::from_tcp(stream).expect("a transport");
        let channel = Channel::<Editor, StreamDriver>::new(&transport, ChannelOptions::default());
        let (sender, changes) = unbounded_channel();

        EditorNotification::attach(&channel, move |notification| {
            let EditorNotification::GameStateChange(change) = notification;
            let _ = sender.send(change.state);
        });

        Self { channel, changes }
    }

    pub async fn watch(&self) -> GameState {
        self.channel
            .send_watch_game(&WatchGame {})
            .expect("a request")
            .await
            .expect("the game's state")
    }

    pub async fn receive_change(&mut self) -> GameState {
        self.receive_change_within(Self::CHANGE_TIMEOUT).await
    }

    pub async fn receive_change_within(&mut self, timeout: Duration) -> GameState {
        tokio::time::timeout(timeout, self.changes.recv())
            .await
            .expect("a change in time")
            .expect("an open channel")
    }

    pub async fn start_server(game_port: u16, idle_timeout: Duration) -> String {
        let server = WatchServer::bind(game_port, idle_timeout)
            .await
            .expect("a listener");
        let endpoint = server.endpoint().expect("an endpoint");

        tokio::task::spawn_local(server.serve(None));

        endpoint
    }
}
