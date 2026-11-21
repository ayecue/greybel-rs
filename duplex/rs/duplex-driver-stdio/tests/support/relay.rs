use duplex_core::{Peer, Port, Protocol, Role, Transport};
use duplex_driver_stdio::StreamDriver;
use duplex_test_support::conformance::calculator;
use tokio::task::JoinHandle;

/// Calculator channel ID used by protocol-independent relays.
pub const CALCULATOR_CHANNEL_ID: u32 =
    <<calculator::Calculator as Peer>::Protocol as Protocol>::CHANNEL_ID;

/// Relays the calculator channel between the user side of `client` and the provider side of `provider` without its
/// protocol: one relay on each transport, their ports joined. Ends when either side closes.
pub fn relay(
    client: &Transport<StreamDriver>,
    provider: &Transport<StreamDriver>,
) -> JoinHandle<()> {
    let mut client_port = None;
    let mut provider_port = None;
    let client_relay = client.spawn_channel(
        CALCULATOR_CHANNEL_ID,
        Role::Provider,
        Role::Client,
        |port| {
            client_port = Some(port);
        },
    );
    let provider_relay = provider.spawn_channel(
        CALCULATOR_CHANNEL_ID,
        Role::Client,
        Role::Provider,
        |port| {
            provider_port = Some(port);
        },
    );
    let join = join_ports(
        client_port.expect("the client port"),
        provider_port.expect("the provider port"),
    );

    tokio::task::spawn_local(async move {
        tokio::join!(client_relay, provider_relay, join);
    })
}

/// Forwards the batches of each port to the other until either closes.
async fn join_ports(first: Port, second: Port) {
    let (first_sender, mut first_receiver) = first.split();
    let (second_sender, mut second_receiver) = second.split();
    let forward_first = async move {
        while let Some(batch) = first_receiver.receive().await {
            if !second_sender.send(&batch) {
                break;
            }
        }
    };
    let forward_second = async move {
        while let Some(batch) = second_receiver.receive().await {
            if !first_sender.send(&batch) {
                break;
            }
        }
    };

    tokio::select! {
        () = forward_first => {}
        () = forward_second => {}
    }
}
