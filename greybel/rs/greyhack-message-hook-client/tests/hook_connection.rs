use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stdio::StreamDriver;
use duplex_test_support::local::run_local;
use greyhack_message_hook_client::{ClientOptions, HookConnection};
use tokio::net::TcpListener;

mod greyhack_1 {
    duplex_core::include_protocol!("$PROTOCOLS/greyhack", major = 1, role = provider);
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
