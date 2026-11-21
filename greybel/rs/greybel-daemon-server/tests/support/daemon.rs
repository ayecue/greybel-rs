use std::path::PathBuf;
use std::time::Duration;

use greybel_daemon_client::DaemonClient;
use greybel_daemon_server::protocol::client::{
    RelayChannel, Start, Stdio, TaskDescription, TaskInfo,
};
use greybel_daemon_server::{DaemonAccess, NativeDaemon, NativeOptions};
use greybel_toolchain::{ReleaseArchive, ReleaseFeed, ToolchainStore};
use tokio::net::TcpListener;
use tokio::task::LocalSet;

/// Runs `test` on a current-thread runtime's `LocalSet`.
pub fn run_local<F: Future>(test: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, test)
}

/// A daemon served on a free port of this test's `LocalSet`, starting the programs of the crate's examples folder.
pub struct TestDaemon {
    pub access: DaemonAccess,
}

impl TestDaemon {
    /// Seconds a test waits for a task to change.
    pub const WAIT: Duration = Duration::from_secs(20);

    /// Serves a daemon that stops after `idle_timeout` without use.
    pub async fn start(idle_timeout: Option<Duration>) -> Self {
        Self::start_with_toolchains(idle_timeout, None).await
    }

    /// Serves a daemon that starts programs of versions in `toolchains`.
    pub async fn start_with_toolchains(
        idle_timeout: Option<Duration>,
        toolchains: Option<ToolchainStore>,
    ) -> Self {
        let port = Self::free_port().await;
        let access = DaemonAccess {
            port,
            token_file: std::env::temp_dir().join(format!(
                "greybel-daemon-{}-{port}.token",
                std::process::id()
            )),
        };
        let options = NativeOptions {
            access: access.clone(),
            idle_timeout,
            program_folder: Self::examples_folder(),
            toolchains,
            version: "0.0.1".to_owned(),
        };

        tokio::task::spawn_local(async move {
            let _ = NativeDaemon::serve(options).await;
        });

        for _ in 0..100 {
            if DaemonClient::connect(&access).await.is_ok() {
                return Self { access };
            }

            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        panic!("the daemon listens on port {port}");
    }

    pub async fn client(&self) -> DaemonClient {
        DaemonClient::connect(&self.access)
            .await
            .expect("connects to the daemon")
    }

    /// Waits until the client's list shows task `id` passing `condition`.
    pub async fn wait_for(
        client: &DaemonClient,
        id: u64,
        condition: impl Fn(&TaskInfo) -> bool,
    ) -> TaskInfo {
        let deadline = tokio::time::Instant::now() + Self::WAIT;

        loop {
            let tasks = client.list().await.expect("lists the tasks");

            if let Some(task) = tasks.into_iter().find(|task| task.id == id)
                && condition(&task)
            {
                return task;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "task {id} reached the condition in time"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The `Start` of `program` with `arguments`, relaying `relays`.
    pub fn start_message(
        program: &str,
        arguments: &[&str],
        stdio: Stdio,
        relays: Vec<RelayChannel>,
        detached: bool,
    ) -> Start<'static> {
        Start {
            task: TaskDescription {
                program: program.to_owned(),
                arguments: arguments
                    .iter()
                    .map(|argument| (*argument).to_owned())
                    .collect(),
                folder: None,
                kind: "test".to_owned(),
                title: format!("Running {program}"),
                group: None,
                toolchain: None,
                program_folder: None,
                stdio,
                detached,
            },
            services: Vec::new().into(),
            relays: relays.into(),
        }
    }

    /// A store in a new temporary folder named after `name` whose versions `versions` have the example `program` as
    /// their greybel program. Its feed has no releases.
    pub fn toolchain_store(name: &str, versions: &[&str], program: &str) -> ToolchainStore {
        let folder =
            std::env::temp_dir().join(format!("greybel-daemon-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);

        for version in versions {
            std::fs::create_dir_all(folder.join(version)).expect("creates the version's folder");
            std::fs::copy(
                Self::examples_folder().join(format!("{program}{}", std::env::consts::EXE_SUFFIX)),
                folder.join(version).join(ReleaseArchive::PROGRAM),
            )
            .expect("copies the program");
        }

        ToolchainStore::new(
            folder,
            ReleaseFeed::at("http://127.0.0.1:9"),
            "greybel-daemon-test",
        )
    }

    /// Copies the example `example` into version `version` of `store` as its program `name`.
    pub fn add_example(store: &ToolchainStore, version: &str, example: &str, name: &str) {
        let suffix = std::env::consts::EXE_SUFFIX;

        std::fs::copy(
            Self::examples_folder().join(format!("{example}{suffix}")),
            store.folder().join(version).join(format!("{name}{suffix}")),
        )
        .expect("copies the example");
    }

    /// The examples folder next to the test executable's `deps` folder.
    pub fn examples_folder() -> PathBuf {
        let executable = std::env::current_exe().expect("the test executable's path");

        executable
            .parent()
            .and_then(std::path::Path::parent)
            .expect("the target folder")
            .join("examples")
    }

    async fn free_port() -> u16 {
        TcpListener::bind(("127.0.0.1", 0))
            .await
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port()
    }
}
