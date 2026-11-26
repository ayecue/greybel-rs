use std::sync::Arc;
use std::time::Duration;

use greyhack_message_hook_client::protocol::provider::{
    CreateContextRpc, DisposeBuildRpc, PerformBuildRpc,
};
use greyhack_message_hook_client::{BuildOutcome, BuildState, ClientError};
use serde_json::Value;

use crate::support::host::{Host, extract_values, handle_game_status, is};
use crate::support::{
    CONTEXT_STEP_EVENTS, PID, create_build_replies, create_context_options, create_context_replies,
    prepare_build, receive_messages, run_line,
};

#[tokio::test]
async fn should_return_the_status_the_game_sends_on_a_health_check() {
    let (_host, client, _rx) =
        Host::connect(env!("CARGO_TARGET_TMPDIR"), Arc::new(handle_game_status)).await;

    let status = client.health_check().await.unwrap();

    client.shutdown().await;

    assert_eq!(status.plugin_version, "1.2.3");
    assert!(status.has_player_client);
}

#[tokio::test]
async fn should_finish_a_performed_build() {
    let (_host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_build_replies::<Value, Value>),
    )
    .await;
    let build = prepare_build(&client).await;

    let outcome = build
        .perform_and_wait(Some(Duration::from_secs(5)))
        .await
        .unwrap();

    client.shutdown().await;

    assert!(matches!(&outcome, BuildOutcome::Completion(_)));
    assert_eq!(outcome.state(), BuildState::Complete);
    assert_eq!(outcome.output(), "built");
}

#[tokio::test]
async fn should_dispose_a_finished_build() {
    let (_host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_build_replies::<Value, Value>),
    )
    .await;
    let build = prepare_build(&client).await;

    build
        .perform_and_wait(Some(Duration::from_secs(5)))
        .await
        .unwrap();

    let disposal = build.dispose().await.unwrap();

    client.shutdown().await;

    assert!(disposal.dispose_success);
}

#[tokio::test]
async fn should_dispose_the_builds_of_a_closed_connection() {
    let (_host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_build_replies::<Value, Value>),
    )
    .await;
    let build = prepare_build(&client).await;
    let id = build.id().to_owned();

    client.shutdown().await;

    let disposal = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let message = rx.recv().await.expect("the proxy disposes the build");

            if is::<DisposeBuildRpc>(&message) {
                return message;
            }
        }
    })
    .await
    .expect("the proxy disposes the build in time");

    assert_eq!(
        extract_values::<DisposeBuildRpc>(&disposal)["build_id"],
        id.as_str()
    );
}

#[tokio::test]
async fn should_end_the_wait_for_a_build_when_the_game_closes_the_connection() {
    let (host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(|message: &Value| {
            if is::<PerformBuildRpc>(message) {
                Vec::new()
            } else {
                create_build_replies::<Value, Value>(message)
            }
        }),
    )
    .await;
    let build = prepare_build(&client).await;
    let wait = tokio::spawn(async move { build.perform_and_wait(None).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(host);

    let outcome = tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("the wait ends once the connection closes")
        .unwrap();

    assert!(
        matches!(outcome, Err(ClientError::Disconnect)),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn should_create_a_context_on_the_games_terminal() {
    let (_host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;

    let context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    client.shutdown().await;

    assert_eq!(context.terminal_pid(), PID);
}

#[tokio::test]
async fn should_deliver_the_events_of_a_context() {
    let (_host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;
    let context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    let names = run_line(&context).await;
    let game = receive_messages(&mut rx, 2).await;

    client.shutdown().await;

    assert_eq!(names, CONTEXT_STEP_EVENTS);
    assert!(is::<CreateContextRpc>(&game[0]));
    assert_eq!(
        extract_values::<CreateContextRpc>(&game[0])["program_name"],
        "myprogram"
    );
}
