//! Tests deployments against a mock message hook; needs the `game` feature.

use duplex_core::Error;
use duplex_test_support::local::run_local;
use greybel_test_support::message_hook::MockMessageHook;

use crate::support::editor::{BuildFailure, Import};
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
