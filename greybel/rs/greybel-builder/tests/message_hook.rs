//! Tests deployments against a mock message hook; needs the `game` feature.

use duplex_core::Error;
use duplex_test_support::local::run_local;
use greybel_test_support::game::message_hook::MockMessageHook;

use crate::support::editor::{BuildFailure, CheckGame, Import};
use crate::support::{Harness, MAIN};

#[test]
fn should_report_a_message_hook_of_another_version_while_importing() {
    let hook = MockMessageHook::with_status("1.2.3", true, Some(2));
    let mut harness = Harness::new(&[(MAIN, "print(1)")]);
    let import = Import {
        root: "file:///project".into(),
        files: vec![MAIN.to_owned()].into(),
        ingame_directory: "/root/import".into(),
        port: hook.port,
    };

    let import_result = run_local(async { harness.request_on_io(&import).await });

    assert!(
        matches!(
            &import_result,
            Err(Error::Failure(BuildFailure::Unreachable { .. }))
        ),
        "{import_result:?}"
    );

    let hook_versions = harness.hook_versions.borrow();

    assert_eq!(hook_versions.len(), 1, "{hook_versions:?}");
    assert_eq!(hook_versions[0].0, "1.2.3");
    assert_ne!(hook_versions[0].1, "1.2.3");
}

#[test]
fn should_report_the_game_the_message_hook_runs_in() {
    let hook = MockMessageHook::with_status("1.2.3", false, None);
    let mut harness = Harness::new(&[]);

    let session = run_local(async { harness.request_on_io(&CheckGame { port: hook.port }).await })
        .expect("the hook responds");

    assert_eq!(
        (
            session.hook_version.as_str(),
            session.game_version.as_str(),
            session.has_player,
            session.is_single_player
        ),
        ("1.2.3", "0.9", true, false)
    );
    assert_ne!(session.target_hook_version, "1.2.3");
}

#[test]
fn should_check_the_game_again_over_the_same_connection() {
    let hook = MockMessageHook::with_status("1.2.3", true, None);
    let mut harness = Harness::new(&[]);

    let sessions = run_local(async {
        let first = harness.request_on_io(&CheckGame { port: hook.port }).await;
        let second = harness.request_on_io(&CheckGame { port: hook.port }).await;

        (first, second)
    });

    assert!(sessions.0.is_ok(), "{:?}", sessions.0);
    assert!(sessions.1.is_ok(), "{:?}", sessions.1);
}

#[test]
fn should_report_a_hook_that_stopped_responding_since_the_last_check() {
    let hook = MockMessageHook::with_status("1.2.3", true, Some(1));
    let mut harness = Harness::new(&[]);

    let sessions = run_local(async {
        let first = harness.request_on_io(&CheckGame { port: hook.port }).await;

        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let second = harness.request_on_io(&CheckGame { port: hook.port }).await;

        (first, second)
    });

    assert!(sessions.0.is_ok(), "{:?}", sessions.0);
    assert!(
        matches!(
            &sessions.1,
            Err(Error::Failure(BuildFailure::Unreachable { .. }))
        ),
        "{:?}",
        sessions.1
    );
}

#[test]
fn should_fail_a_game_check_when_nothing_responds() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut harness = Harness::new(&[]);

    let session = run_local(async { harness.request_on_io(&CheckGame { port }).await });

    assert!(
        matches!(
            &session,
            Err(Error::Failure(BuildFailure::Unreachable { .. }))
        ),
        "{session:?}"
    );
}
