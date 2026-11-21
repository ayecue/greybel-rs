use duplex_core::{Channel, ChannelOptions, ErrorCode};
use duplex_test_support::conformance::user;
use greybel_daemon_server::protocol::client::{ChannelRole, Stdio, TaskEnd};

use crate::support::builder::{self, Editor, TranspileMode, TranspileSettings};
use crate::support::daemon::{TestDaemon, run_local};
use crate::support::relay::relay;

#[test]
fn should_relay_a_programs_own_protocol_to_the_controlling_client() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.client().await;
        let task = client
            .start(&TestDaemon::start_message(
                "relayed-builder",
                &[],
                Stdio::Protocol,
                vec![relay::<Editor>(ChannelRole::Provider)],
                false,
            ))
            .await
            .expect("starts the builder");
        let editor = Channel::<Editor, _>::new(client.transport(), ChannelOptions::default());
        let code = editor
            .send(&builder::Transform {
                code: "print(1 + 2)".into(),
                transpile: TranspileSettings {
                    mode: TranspileMode::Default,
                    obfuscation: false,
                    strict_mode: false,
                    variables: std::collections::BTreeMap::default(),
                    excluded_names: Vec::new(),
                    disabled_syntax: None,
                    multiline_strings: None,
                },
            })
            .expect("sends the transform")
            .await;

        assert_eq!(
            (task.has_controller, code.as_deref()),
            (true, Ok("print(1+2)"))
        );
    });
}

#[test]
fn should_end_a_task_with_its_controlling_client_unless_detached() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let observer = daemon.client().await;
        let mut ends = Vec::new();

        for detached in [false, true] {
            let client = daemon.client().await;
            let task = client
                .start(&TestDaemon::start_message(
                    "relayed-calculator",
                    &[],
                    Stdio::Protocol,
                    vec![relay::<user::User>(ChannelRole::Provider)],
                    detached,
                ))
                .await
                .expect("starts the calculator");

            client.channel().close(ErrorCode::ClosedChannel);

            let task = TestDaemon::wait_for(&observer, task.id, |task| !task.has_controller).await;

            tokio::time::sleep(std::time::Duration::from_millis(200)).await;

            let task = TestDaemon::wait_for(&observer, task.id, |_| true).await;

            ends.push(task.end.clone());
            observer.stop(task.id).await.ok();
        }

        assert_eq!(
            ends,
            vec![
                Some(TaskEnd::Termination {
                    reason: "its controlling connection closed".to_owned(),
                }),
                None,
            ]
        );
    });
}

#[test]
fn should_transfer_task_control_to_another_client() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let first = daemon.client().await;
        let task = first
            .start(&TestDaemon::start_message(
                "relayed-calculator",
                &[],
                Stdio::Protocol,
                vec![relay::<user::User>(ChannelRole::Provider)],
                false,
            ))
            .await
            .expect("starts the calculator");
        let first_user = Channel::<user::User, _>::new(
            first.transport(),
            ChannelOptions::without_health_checks(),
        );
        let first_sum = first_user
            .send(&user::Add { a: 1, b: 1 })
            .expect("sends the sum")
            .await;
        let second = daemon.client().await;
        let attached = second.attach(task.id).await.expect("attaches the task");
        let first_closed = first_user.close_event().await;
        let second_user = Channel::<user::User, _>::new(
            second.transport(),
            ChannelOptions::without_health_checks(),
        );
        let second_sum = second_user
            .send(&user::Add { a: 2, b: 3 })
            .expect("sends the sum")
            .await;
        let detached = first.detach(task.id).await;

        assert_eq!(
            (
                first_sum,
                attached.has_controller,
                first_closed,
                second_sum,
                detached.is_err()
            ),
            (Ok(2), true, ErrorCode::ConnectionLoss, Ok(5), true)
        );

        second.stop(task.id).await.expect("stops the task");
    });
}
