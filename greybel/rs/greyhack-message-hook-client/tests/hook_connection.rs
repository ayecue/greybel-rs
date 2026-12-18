use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use duplex_test_support::local::run_local;
use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::protocol::provider::SessionChangeRpc;
use greyhack_message_hook_client::{ClientError, ClientOptions, HookConnection};
use tokio::net::TcpListener;

mod greyhack_1 {
    pub use crate::bindings::greyhack_provider::*;
}

fn start_hook_1() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");

    listener
        .set_nonblocking(true)
        .expect("a non-blocking listener");

    let port = listener.local_addr().expect("an address").port();

    std::thread::spawn(move || {
        run_local(async move {
            let listener = TcpListener::from_std(listener).expect("a listener");
            let (socket, _) = listener.accept().await.expect("a connection");
            let transport = StreamDriver::from_tcp(socket).expect("a transport");
            let channel = Channel::<greyhack_1::MessageHook, StreamDriver>::new(
                &transport,
                ChannelOptions::default(),
            );

            channel.close_event().await;
        });
    });

    port
}

#[tokio::test]
async fn should_ask_to_update_a_hook_of_another_protocol_version() {
    let port = start_hook_1();

    let failure = HookConnection::open(ClientOptions::with_port(port))
        .await
        .expect_err("a refusal");

    assert!(failure.is_version_refusal(), "{failure:?}");
    assert_eq!(
        failure.to_string(),
        format!(
            "Grey Hack's message hook on port {port} speaks another protocol version than Greybel; \
             `greybel game hook install` updates it."
        )
    );
}

#[tokio::test]
async fn should_receive_the_session_changes_the_hook_sends() {
    let hook = MockMessageHook::with_status("1.2.3", true, None);
    let mut connection = HookConnection::open(ClientOptions::with_port(hook.port))
        .await
        .expect("a connection");

    hook.push(SessionChangeRpc {
        has_player_client: false,
        is_single_player: true,
        plugin_version: "1.2.3".into(),
        game_version: "0.9".into(),
    });

    let mut has_player = connection.status().has_player_client;

    while has_player {
        has_player = connection
            .receive_status()
            .await
            .expect("a status")
            .has_player_client;
    }

    assert!(connection.status().status);
    assert!(connection.status().is_single_player);
}

#[tokio::test]
async fn should_fail_to_receive_a_status_once_the_game_closes_the_connection() {
    let hook = MockMessageHook::with_status("1.2.3", true, None);
    let mut connection = HookConnection::open(ClientOptions::with_port(hook.port))
        .await
        .expect("a connection");

    hook.close();

    let failure = loop {
        if let Err(failure) = connection.receive_status().await {
            break failure;
        }
    };

    assert!(
        matches!(failure.source, ClientError::Disconnect),
        "{failure:?}"
    );
}
