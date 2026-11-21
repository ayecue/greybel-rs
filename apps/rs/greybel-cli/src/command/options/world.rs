//! Options for selecting the world used by simulated programs.

use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use greybel_daemon_client::ProgramLauncher;
use greybel_runtime_client::{
    DEFAULT_IDLE_TIMEOUT, RuntimeWorld, WorldServerCommand, WorldService,
};

use super::DaemonOptions;
use crate::report::Failure;

/// World server options of commands that run programs in the simulated world.
#[derive(Debug, Clone, Args)]
pub struct WorldOptions {
    /// Address of a world server to run programs in, instead of the seed's world server of this machine's daemon.
    #[arg(long, value_name = "ADDRESS")]
    pub world: Option<String>,
    /// Run programs in a world server of their own, which the daemon stores in memory, instead of the seed's world
    /// server shared with other commands and editors. `--world` takes precedence.
    #[arg(long, env = "GREYBEL_OWN_WORLD")]
    pub own_world: bool,
    #[command(flatten)]
    pub daemon: DaemonOptions,
    /// Seconds without connections before a world server started for this command stops; 0 disables the timeout.
    #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_IDLE_TIMEOUT.as_secs())]
    pub world_idle_timeout: u64,
    /// Folder where a world server started for this command saves each seed's world [default: `greybel/worlds` in
    /// the user's data folder].
    #[arg(long, value_name = "FOLDER", env = "GREYBEL_WORLDS")]
    pub worlds: Option<PathBuf>,
}

impl WorldOptions {
    /// The world of the runtimes the command starts: the seed's world server of this machine's daemon unless
    /// `--world` or `--own-world` selects another server.
    pub fn runtime_world(&self) -> Result<RuntimeWorld, Failure> {
        if let Some(address) = &self.world {
            return Ok(RuntimeWorld::Address(address.clone()));
        }

        let service = self.world_service()?;

        Ok(if self.own_world {
            RuntimeWorld::Private(service)
        } else {
            RuntimeWorld::Service(service)
        })
    }

    pub fn launcher(&self) -> Result<ProgramLauncher, Failure> {
        self.daemon.launcher()
    }

    /// The world servers of this machine's daemon, `greyhack-world-server` beside this program.
    pub fn world_service(&self) -> Result<WorldService, Failure> {
        let server = DaemonOptions::program_folder()?.join(format!(
            "greyhack-world-server{}",
            std::env::consts::EXE_SUFFIX
        ));
        let (access, daemon) = self.daemon.access()?;

        Ok(WorldService::new(
            access,
            daemon,
            WorldServerCommand::new(server, Vec::<String>::new()).with_worlds(self.worlds.clone()),
            Duration::from_secs(self.world_idle_timeout),
        ))
    }
}
