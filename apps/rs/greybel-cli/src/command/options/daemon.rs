//! Options for the machine's daemon, which starts the runtimes, builders and world servers of a command.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use clap::Args;
use greybel_builder_client::{BuilderClient, DeployReport};
use greybel_daemon_client::{DaemonCommand, ProgramLauncher};
use greybel_daemon_server::{DAEMON_IDLE_TIMEOUT, DaemonAccess};
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;

use crate::report::Failure;

/// The daemon of this machine that the command requests its programs from.
#[derive(Debug, Clone, Args)]
pub struct DaemonOptions {
    /// Port of this machine's daemon, which starts the command's runtime or builder and the world server of a run's
    /// seed, shared with other commands and editors. When no daemon runs there, the command starts one.
    #[arg(long, value_name = "PORT", env = "GREYBEL_DAEMON_PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    pub daemon_port: u16,
    /// Seconds without connections and running tasks before a daemon started by this command stops; 0 never stops it.
    #[arg(long, value_name = "SECONDS", env = "GREYBEL_DAEMON_IDLE_TIMEOUT", default_value_t = DAEMON_IDLE_TIMEOUT.as_secs())]
    pub daemon_idle_timeout: u64,
    /// Updates a daemon older than this program to the newest compatible release when the command connects to it,
    /// once no runs or builds use it; without, the command fails and suggests `greybel daemon update`.
    #[arg(long, env = "GREYBEL_DAEMON_AUTO_UPDATE")]
    pub daemon_auto_update: bool,
}

impl DaemonOptions {
    /// Starts the programs beside this one, such as `greybel-runtime`, as tasks of this machine's daemon, which
    /// `greybel-daemon` serves when none runs.
    pub fn launcher(&self) -> Result<ProgramLauncher, Failure> {
        let (access, command) = self.access()?;

        Ok(ProgramLauncher::new(
            access,
            command,
            Self::program_folder()?,
        ))
    }

    /// Has the daemon start a builder that reads the files of the project in `root` and reports deployments to
    /// `report`.
    pub async fn start_builder(
        &self,
        root: Uri,
        report: Rc<dyn DeployReport>,
    ) -> Result<BuilderClient, Failure> {
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([root]));

        BuilderClient::start(&self.launcher()?, documents, report)
            .await
            .map_err(|error| Failure::new("Build error", error.to_string()))
    }

    /// The daemon of `--daemon-port` and the command that starts it.
    pub fn access(&self) -> Result<(DaemonAccess, DaemonCommand), Failure> {
        let daemon =
            Self::program_folder()?.join(format!("greybel-daemon{}", std::env::consts::EXE_SUFFIX));

        let command = DaemonCommand::new(
            daemon,
            Vec::<String>::new(),
            Duration::from_secs(self.daemon_idle_timeout),
        );

        Ok((
            DaemonAccess::on_port(self.daemon_port),
            if self.daemon_auto_update {
                command.with_automatic_update(env!("CARGO_PKG_VERSION"))
            } else {
                command
            },
        ))
    }

    /// The folder of this program, which contains the programs the daemon starts for it.
    pub fn program_folder() -> Result<PathBuf, Failure> {
        std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|path| {
                path.parent()
                    .map(PathBuf::from)
                    .ok_or_else(|| "it has no folder".to_owned())
            })
            .map_err(|error| {
                Failure::new(
                    "Daemon error",
                    format!("greybel can't find its program file: {error}"),
                )
            })
    }
}
