use greybel_daemon_client::RequestFailure;
use greybel_daemon_server::protocol::client::{
    StartFailure, Stdio, TaskEnd, ToolchainFailure, ToolchainLookupFailure,
};

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::toolchain::create_toolchain_request;

#[test]
fn should_start_a_program_from_an_installed_version_that_meets_the_requirement() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("requirement", &["0.4.1", "0.5.0"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message("greybel", &[], Stdio::Protocol, Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.0", Some("^0.4")));

        let task = client.start(&start_message).await.expect("starts the task");

        TestDaemon::wait_for(&client, task.id, |task| task.state.is_some()).await;
        client.stop(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (task.toolchain_version.as_deref(), ended_task.end),
            (
                Some("0.4.1"),
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                })
            )
        );
    });
}

#[test]
fn should_return_the_program_path_of_an_installed_version() {
    run_local(async {
        let toolchains = TestDaemon::create_toolchain_store("path", &["0.4.1"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let path = client
            .program_path(&create_toolchain_request("0.4.1", None), "greybel")
            .await
            .expect("finds the program");
        let listed_toolchains = client.toolchains().await.expect("lists the versions");

        assert_eq!(
            (
                path.version.as_str(),
                std::path::PathBuf::from(&path.program_path).starts_with(folder.join("0.4.1")),
                listed_toolchains.len()
            ),
            ("0.4.1", true, 1)
        );
    });
}

#[test]
fn should_refuse_a_version_it_can_neither_find_nor_install() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("unavailable", &["0.4.1"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message("greybel", &[], Stdio::Text, Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.3.0", Some("^0.3")));

        let refusal = client.start(&start_message).await;

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(StartFailure::Toolchain { .. }))
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_refuse_a_toolchain_without_a_store() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let refusal = client
            .program_path(&create_toolchain_request("0.4.1", None), "greybel")
            .await;

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(
                    ToolchainLookupFailure::Toolchain { .. }
                ))
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_remove_only_a_version_no_running_task_uses() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("removal", &["0.4.1", "0.5.0"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message("greybel", &[], Stdio::Protocol, Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.1", None));

        let task = client.start(&start_message).await.expect("starts the task");
        let refusal = client.remove_toolchain("0.4.1").await;
        let removal = client.remove_toolchain("0.5.0").await;
        let absent_result = client.remove_toolchain("0.5.0").await;

        client.stop(task.id).await.expect("stops the task");

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(ToolchainFailure::InUse { ref version })) if version == "0.4.1"
            ),
            "{refusal:?}"
        );
        assert_eq!(removal.expect("removes the version").version, "0.5.0");
        assert!(
            matches!(
                absent_result,
                Err(RequestFailure::Refusal(ToolchainFailure::Absent { .. }))
            ),
            "{absent_result:?}"
        );
        assert!(folder.join("0.4.1").is_dir() && !folder.join("0.5.0").exists());
    });
}

#[test]
fn should_remove_no_version_a_task_of_another_daemon_uses() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("shared", &["0.4.1", "0.5.0"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let task_daemon = TestDaemon::start_with_toolchains(None, Some(toolchains.clone())).await;
        let other_daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = task_daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message("greybel", &[], Stdio::Protocol, Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.1", None));

        let task = client.start(&start_message).await.expect("starts the task");
        let refusal = other_daemon
            .connect_client()
            .await
            .remove_toolchain("0.4.1")
            .await;

        client.stop(task.id).await.expect("stops the task");

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(ToolchainFailure::InUse { ref version })) if version == "0.4.1"
            ),
            "{refusal:?}"
        );
        assert!(folder.join("0.4.1").is_dir());
    });
}

#[test]
fn should_find_an_installed_version_without_installing_another() {
    run_local(async {
        let toolchains = TestDaemon::create_toolchain_store("find", &["0.4.1"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let toolchain = client
            .find_toolchain(&create_toolchain_request("0.4.0", Some("^0.4")), "greybel")
            .await
            .expect("finds the version");
        let absent_result = client
            .find_toolchain(&create_toolchain_request("0.5.0", None), "greybel")
            .await;

        assert_eq!(toolchain.version, "0.4.1");
        assert!(
            matches!(
                &absent_result,
                Err(RequestFailure::Refusal(ToolchainLookupFailure::Toolchain { message }))
                    if message == "greybel 0.5.0 is not installed"
            ),
            "{absent_result:?}"
        );
    });
}
