use std::sync::Arc;

use greybel_runtime::Runtime;
use greybel_runtime::protocol::{Environment, Exit, Launch, LaunchFailure};
use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::protocol::provider::{
    CreateContextRpc, CreatedContextRpc, FinishedContextRpc, MessageHookNotification,
    RefusedRequestRpc, StatusRpc,
};

use crate::support::host::{create_setup, launch, run};

#[test]
fn should_report_a_message_hook_of_another_version_and_continue() {
    let setup = create_setup("print(1)", Vec::new());
    let hook = MockMessageHook::with_status("1.2.3", false, None);

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert!(
            matches!(&exit, Err(LaunchFailure::Invalid { message, .. }) if message.contains("needs a single-player game")),
            "{exit:?}"
        );

        let hook_versions = setup.hook_versions.borrow();

        assert_eq!(hook_versions.len(), 1, "{hook_versions:?}");
        assert_eq!(hook_versions[0].0, "1.2.3");
        assert_ne!(hook_versions[0].1, "1.2.3");
    });
}

#[test]
fn should_run_without_a_profile_when_the_hook_has_no_profile_capability() {
    let setup = create_setup("print(1)", Vec::new());
    let mut hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => vec![
                MockMessageHook::create_reply(CreatedContextRpc {
                    context_id: create.context_id.clone(),
                    terminal_pid: 42,
                }),
                MockMessageHook::create_reply(FinishedContextRpc {
                    context_id: create.context_id.clone(),
                    failed: false,
                }),
            ],
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                profile: Some(crate::support::editor::PROFILE_FUNCTIONS),
                ..launch(false, &[])
            })
            .await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert!(
            setup
                .logs
                .borrow()
                .iter()
                .any(|message| message.contains("profiling needs message hook"))
        );

        while let Ok(message) = hook.messages.try_recv() {
            if let MessageHookNotification::CreateContextRpc(create) = message {
                assert!(!create.profile);
            }
        }
    });
}

#[test]
fn should_report_the_reason_of_a_refused_request() {
    let setup = create_setup("print(1)", Vec::new());
    let hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => {
                vec![MockMessageHook::create_reply(RefusedRequestRpc {
                    request: i32::try_from(<CreateContextRpc as duplex_core::Message>::ID)
                        .expect("a message id"),
                    key: create.context_id.clone(),
                    reason: "This needs a single-player game.".into(),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert!(
            matches!(&exit, Err(LaunchFailure::Unreachable { message }) if message.ends_with("This needs a single-player game.")),
            "{exit:?}"
        );
    });
}
