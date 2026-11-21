//! Updates and stops the machine's Greybel daemon, which `greybel-daemon` serves and which starts and supervises the
//! programs of Greybel's apps, and lists and stops its tasks.

use clap::{Args, Subcommand};
use greybel_daemon_client::{
    ConnectFailure, DaemonClient, DaemonHostClient, RequestFailure, UpdateRefusal,
};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{TaskEnd, TaskInfo};

use super::CommandRuntime;
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct DaemonCommand {
    #[command(subcommand)]
    action: DaemonAction,
}

#[derive(Debug, Subcommand)]
enum DaemonAction {
    /// Ends every task and stops the daemon.
    Stop {
        #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
        port: u16,
    },
    /// Replaces the daemon with the daemon of the newest release, or of `--version`, which it installs. Refuses while
    /// tasks other than world servers run, unless `--force` stops them.
    Update {
        #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
        port: u16,
        /// A version such as `0.4.1`; the newest release when omitted.
        #[arg(long, value_name = "VERSION")]
        version: Option<String>,
        /// Stops running tasks, such as runs and builds, before the update.
        #[arg(long)]
        force: bool,
    },
}

/// Lists the tasks of the daemon.
#[derive(Debug, Args)]
pub struct TaskListCommand {
    /// Port of the daemon.
    #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    port: u16,
    /// Also lists tasks that ended.
    #[arg(long)]
    all: bool,
}

/// Ends a task of the daemon.
#[derive(Debug, Args)]
pub struct TaskStopCommand {
    /// Id of the task, as `greybel ps` lists it.
    task: u64,
    /// Port of the daemon.
    #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    port: u16,
}

impl DaemonCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        match self.action {
            DaemonAction::Stop { port } => runtime.block_on(async {
                Self::connect_host(port).await?.shutdown().await;
                println!("The daemon on port {port} stopped.");

                Ok(())
            }),
            DaemonAction::Update {
                port,
                version,
                force,
            } => runtime.block_on(Self::update(port, version.as_deref(), force)),
        }
    }

    async fn update(port: u16, version: Option<&str>, force: bool) -> Result<(), Failure> {
        let host = Self::connect_host(port).await?;
        let previous = host.description().version.clone();
        let result = host.update(version, None, force).await.map_err(|failure| {
            let refusal = UpdateRefusal {
                port,
                failure: match failure {
                    RequestFailure::Refusal(failure) => Some(failure),
                    RequestFailure::Connection => None,
                },
            };

            Failure::new("Daemon error", refusal.to_string())
        })?;

        if result.is_replacement {
            println!(
                "The daemon on port {port} was updated from greybel {previous} to {} (process {}).",
                result.version, result.pid
            );
        } else {
            println!(
                "The daemon on port {port} already is greybel {}.",
                result.version
            );
        }

        Ok(())
    }

    async fn connect_host(port: u16) -> Result<DaemonHostClient, Failure> {
        DaemonHostClient::connect(&DaemonAccess::on_port(port))
            .await
            .map_err(|failure| Self::connect_failure(port, failure))
    }

    async fn connect(port: u16) -> Result<DaemonClient, Failure> {
        DaemonClient::connect(&DaemonAccess::on_port(port))
            .await
            .map_err(|failure| Self::connect_failure(port, failure))
    }

    fn connect_failure(port: u16, failure: ConnectFailure) -> Failure {
        match failure {
            ConnectFailure::Absent { .. } => {
                Failure::new("Daemon error", format!("No daemon runs on port {port}."))
            }
            failure => Failure::new("Daemon error", failure.to_string()),
        }
    }
}

impl TaskListCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        runtime.block_on(async {
            let client = DaemonCommand::connect(self.port).await?;
            let tasks = client
                .list()
                .await
                .map_err(|failure| Failure::new("Daemon error", failure.to_string()))?;
            let tasks: Vec<&TaskInfo> = tasks
                .iter()
                .filter(|task| self.all || task.end.is_none())
                .collect();

            if tasks.is_empty() {
                println!(
                    "{}",
                    if self.all {
                        "No tasks."
                    } else {
                        "No tasks run."
                    }
                );

                return Ok(());
            }

            println!("{:>5}  {:<8}  {:<22}  TITLE", "ID", "KIND", "STATE");

            for task in tasks {
                println!(
                    "{:>5}  {:<8}  {:<22}  {}",
                    task.id,
                    task.description.kind,
                    TaskRow(task).state(),
                    task.description.title
                );

                if let Some(progress) = &task.progress {
                    let items = progress
                        .current
                        .zip(progress.total)
                        .map(|(current, total)| format!(" ({current} of {total})"))
                        .unwrap_or_default();

                    println!("{:>5}  {}{items}", "", progress.text);
                }
            }

            Ok(())
        })
    }
}

impl TaskStopCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        runtime.block_on(async {
            let client = DaemonCommand::connect(self.port).await?;

            client.stop(self.task).await.map_err(|failure| {
                Failure::new(
                    "Daemon error",
                    format!("Task {} can't be stopped: {failure}", self.task),
                )
            })?;
            println!("Task {} is stopping.", self.task);

            Ok(())
        })
    }
}

/// A task's state column.
struct TaskRow<'a>(&'a TaskInfo);

impl TaskRow<'_> {
    fn state(&self) -> String {
        let task = self.0;

        match &task.end {
            None if task.has_controller => "running".to_owned(),
            None if task.description.detached => "running, detached".to_owned(),
            None => "running, no client".to_owned(),
            Some(TaskEnd::Exit { code: Some(code) }) => format!("exited with {code}"),
            Some(TaskEnd::Exit { code: None }) => "exited".to_owned(),
            Some(TaskEnd::Termination { .. }) => "stopped".to_owned(),
            Some(TaskEnd::Failure { .. }) => "failed".to_owned(),
        }
    }
}
