use duplex_core::{Channel, ChannelOptions, ErrorCode, Role};
use duplex_test_support::conformance::calculator::CalculatorRouter;
use duplex_test_support::conformance::{Adder, calculator, user};
use duplex_test_support::local::run_local;

use crate::support::relay::{CALCULATOR_CHANNEL_ID, relay};
use crate::support::stream::transports;

#[test]
fn should_relay_a_channel_between_two_transports_without_its_protocol() {
    run_local(async {
        let (user_side, client) = transports();
        let (provider, calculator_side) = transports();
        let calculator = Channel::<calculator::Calculator, _>::new(
            &calculator_side,
            ChannelOptions::without_health_checks(),
        );
        let user =
            Channel::<user::User, _>::new(&user_side, ChannelOptions::without_health_checks());

        Adder.attach(&calculator);

        let relaying = relay(&client, &provider);
        let sum = user
            .send(&user::Add { a: 2, b: 3 })
            .expect("the request is sent")
            .await;

        assert_eq!(sum, Ok(5));
        assert!(client.has_channel(CALCULATOR_CHANNEL_ID, Role::Provider));
        assert!(!client.has_channel(CALCULATOR_CHANNEL_ID, Role::Client));

        relaying.abort();
    });
}

#[test]
fn should_serve_a_new_client_once_the_relayed_one_closes() {
    run_local(async {
        let (provider, calculator_side) = transports();
        let calculator = Channel::<calculator::Calculator, _>::new(
            &calculator_side,
            ChannelOptions::without_health_checks(),
        );

        Adder.attach(&calculator);

        let (first_side, first_client) = transports();
        let first =
            Channel::<user::User, _>::new(&first_side, ChannelOptions::without_health_checks());
        let first_relay = relay(&first_client, &provider);
        let first_sum = first
            .send(&user::Add { a: 1, b: 1 })
            .expect("the request is sent")
            .await;

        first_client.close_all(ErrorCode::ClosedChannel);

        let first_closed = first.close_event().await;
        let _ = first_relay.await;
        let (second_side, second_client) = transports();
        let second =
            Channel::<user::User, _>::new(&second_side, ChannelOptions::without_health_checks());
        let second_relay = relay(&second_client, &provider);
        let second_sum = second
            .send(&user::Add { a: 2, b: 3 })
            .expect("the request is sent")
            .await;

        assert_eq!(
            (first_sum, first_closed, second_sum),
            (Ok(2), ErrorCode::ClosedChannel, Ok(5))
        );

        second_relay.abort();
    });
}

#[test]
fn should_relay_a_message_larger_than_a_batch() {
    run_local(async {
        let (user_side, client) = transports();
        let (provider, calculator_side) = transports();
        let calculator = Channel::<calculator::Calculator, _>::new(
            &calculator_side,
            ChannelOptions::without_health_checks(),
        );
        let user =
            Channel::<user::User, _>::new(&user_side, ChannelOptions::without_health_checks());
        let (sender, receiver) = tokio::sync::oneshot::channel();
        let sender = std::cell::RefCell::new(Some(sender));

        calculator.on::<calculator::Log<'static>>(move |log, _next| {
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(log.text.len());
            }
        });

        let relaying = relay(&client, &provider);

        user.send(&user::Log {
            text: "x".repeat(200_000).into(),
        })
        .expect("the message is sent");

        assert_eq!(receiver.await, Ok(200_000));

        relaying.abort();
    });
}
