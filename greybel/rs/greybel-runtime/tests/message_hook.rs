use greybel_runtime::Runtime;
use greybel_runtime::protocol::{Environment, Launch, LaunchFailure};
use greybel_test_support::game::message_hook::MockMessageHook;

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
            matches!(&exit, Err(LaunchFailure::Unreachable { message }) if message.contains("single-player")),
            "{exit:?}"
        );

        let hook_versions = setup.hook_versions.borrow();

        assert_eq!(hook_versions.len(), 1, "{hook_versions:?}");
        assert_eq!(hook_versions[0].0, "1.2.3");
        assert_ne!(hook_versions[0].1, "1.2.3");
    });
}
