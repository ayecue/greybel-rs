use std::time::Duration;

use greybel_daemon_client::{DaemonClient, DaemonCommand, RequestFailure};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    StartFailure, Stdio, TaskEnd, TaskProgress, Workspace,
};
use greybel_test_support::TempFolder;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpListener;

use crate::support::daemon::{TestDaemon, run_local};

#[test]
fn should_record_what_a_program_reports_and_stop_it_on_request() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start(&TestDaemon::create_start_message(
                "task-reporter",
                &[],
                Stdio::Protocol,
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");
        let reported_task =
            TestDaemon::wait_for(&client, task.id, |task| !task.log.is_empty()).await;

        client.stop(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (
                reported_task.progress,
                reported_task.state.as_deref(),
                reported_task.output.as_deref(),
                reported_task.log,
                ended_task.end,
            ),
            (
                Some(TaskProgress {
                    text: "Creating files".to_owned(),
                    current: Some(2),
                    total: Some(5),
                }),
                Some("waits for the stop"),
                Some("hello"),
                vec!["reported".to_owned()],
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                }),
            )
        );
    });
}

#[test]
fn should_kill_a_program_that_ignores_the_stop_request() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start(&TestDaemon::create_start_message(
                "task-reporter",
                &["ignore-stop"],
                Stdio::Protocol,
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");

        TestDaemon::wait_for(&client, task.id, |task| task.state.is_some()).await;
        client.stop(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (ended_task.end, ended_task.pid),
            (
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                }),
                None
            )
        );
    });
}

#[test]
fn should_end_the_descendants_of_a_stopped_task() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start(&TestDaemon::create_start_message(
                "task-reporter",
                &["ignore-stop", "spawn-descendant"],
                Stdio::Protocol,
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");
        let running = TestDaemon::wait_for(&client, task.id, |task| {
            task.log.iter().any(|line| line.starts_with("descendant:"))
        })
        .await;
        let descendant: u32 = running
            .log
            .iter()
            .find_map(|line| line.strip_prefix("descendant:"))
            .and_then(|pid| pid.parse().ok())
            .expect("the descendant's process id");
        let started = TestDaemon::is_process_running(descendant);

        client.stop(task.id).await.expect("stops the task");
        TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert!(started && TestDaemon::wait_for_process_end(descendant).await);
    });
}

#[test]
fn should_refuse_a_program_outside_the_program_folder() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let refusal = client
            .start(&TestDaemon::create_start_message(
                "sh",
                &[],
                Stdio::Text,
                Vec::new(),
                true,
            ))
            .await;

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(StartFailure::UnknownProgram { ref program, .. })) if program == "sh"
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_record_the_exit_of_a_text_program_with_its_output() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start(&TestDaemon::create_start_message(
                "relayed-calculator",
                &[],
                Stdio::Text,
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");
        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(ended_task.end, Some(TaskEnd::Exit { code: Some(0) }));
    });
}

#[test]
fn should_list_the_workspaces_of_open_connections() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let editor = daemon.connect_client().await;
        let workspace = Workspace {
            folder: "/projects/viper".to_owned(),
            name: "viper".to_owned(),
            client: "VS Code".to_owned(),
        };

        editor.open_workspace(workspace.clone());

        let other_client = daemon.connect_client().await;
        let open_workspaces = other_client
            .workspaces()
            .await
            .expect("lists the workspaces");

        editor
            .channel()
            .close(duplex_core::ErrorCode::ClosedChannel);
        tokio::time::sleep(Duration::from_millis(100)).await;

        let workspaces_after_close = other_client
            .workspaces()
            .await
            .expect("lists the workspaces");

        assert_eq!(
            (open_workspaces, workspaces_after_close),
            (vec![workspace], Vec::new())
        );
    });
}

#[test]
fn should_start_a_daemon_when_the_daemon_on_its_port_closes_the_connection_while_it_stops() {
    run_local(async {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("binds a port");
        let port = listener.local_addr().expect("the bound port").port();
        let access = DaemonAccess {
            port,
            token_file: std::env::temp_dir().join(format!(
                "greybel-daemon-{}-{port}.token",
                std::process::id()
            )),
        };

        std::fs::write(&access.token_file, "previous").expect("writes the previous daemon's token");
        tokio::task::spawn_local(async move {
            let (connection, _) = listener.accept().await.expect("accepts the client");

            drop(listener);
            drop(connection);
        });

        let command = DaemonCommand::new(
            TestDaemon::examples_folder()
                .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
            Vec::<String>::new(),
            Duration::from_secs(5),
        );
        let client = DaemonClient::connect_or_start(&access, &command)
            .await
            .expect("starts a daemon");

        assert_eq!(client.info().version, "0.0.1");
    });
}

#[test]
fn should_name_the_port_setting_when_another_program_uses_the_daemon_port() {
    run_local(async {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("binds a port");
        let port = listener.local_addr().expect("the bound port").port();
        let folder = TempFolder::new("greybel-other-program", std::iter::empty::<(&str, &str)>());
        let access = DaemonAccess {
            port,
            token_file: folder.path().join(format!("{port}.token")),
        };

        tokio::task::spawn_local(async move {
            let mut connections = Vec::new();

            while let Ok((mut connection, _)) = listener.accept().await {
                let _ = connection.write_all(&[0xff; 64]).await;

                connections.push(connection);
            }
        });

        let command = DaemonCommand::new(
            TestDaemon::examples_folder()
                .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
            Vec::<String>::new(),
            Duration::from_secs(5),
        );
        let without_token = DaemonClient::connect_or_start(&access, &command)
            .await
            .err()
            .map(|failure| failure.to_string());

        std::fs::write(&access.token_file, "token").expect("writes a token file");

        let with_token = DaemonClient::connect_or_start(&access, &command)
            .await
            .err()
            .map(|failure| failure.to_string());
        let message = format!(
            "port {port} is used by another program or another user's Greybel daemon; choose another port with --daemon-port \
             or GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code"
        );

        assert_eq!(
            (without_token.as_deref(), with_token.as_deref()),
            (Some(message.as_str()), Some(message.as_str()))
        );
    });
}

#[test]
fn should_stop_after_the_idle_timeout_without_connections_or_tasks() {
    run_local(async {
        // Windows takes a second to refuse a connection, which waiting for the daemon to listen may take.
        let idle_timeout = Duration::from_secs(3);
        let daemon = TestDaemon::start(Some(idle_timeout)).await;
        let client = daemon.connect_client().await;

        tokio::time::sleep(idle_timeout + Duration::from_millis(500)).await;

        let is_reachable_with_client = DaemonClient::connect(&daemon.access).await.is_ok();

        drop(client);
        tokio::time::sleep(idle_timeout * 2).await;

        let is_reachable_after_idle = DaemonClient::connect(&daemon.access).await.is_ok();

        assert_eq!(
            (is_reachable_with_client, is_reachable_after_idle),
            (true, false)
        );
    });
}
