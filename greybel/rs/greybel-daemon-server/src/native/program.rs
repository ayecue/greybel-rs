use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::Args;
use tokio::task::LocalSet;

use super::daemon::{NativeDaemon, NativeOptions};
use crate::{DAEMON_IDLE_TIMEOUT, DaemonAccess};

/// The `greybel-daemon` program: serves the machine's daemon on a loopback port, prints the port on the first output
/// line, and runs until it is stopped, updated or idle.
#[derive(Debug, Args)]
pub struct DaemonProgram {
    /// Loopback port; 0 picks a free one.
    #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    port: u16,
    /// File the daemon writes the token of its connections to [default: `greybel/daemon/<port>.token` in the user's
    /// data folder].
    #[arg(long, value_name = "FILE")]
    token_file: Option<PathBuf>,
    /// Seconds without connections and running tasks before the daemon stops; 0 never stops it.
    #[arg(long, value_name = "SECONDS", default_value_t = DAEMON_IDLE_TIMEOUT.as_secs())]
    idle_timeout: u64,
    /// Folder of the programs tasks without a toolchain start; defaults to this program's folder.
    #[arg(long, value_name = "FOLDER")]
    programs: Option<PathBuf>,
    /// Folder of the installed versions of greybel that tasks with a toolchain start from [default:
    /// `greybel/toolchains` in the user's data folder].
    #[arg(long, value_name = "FOLDER", env = "GREYBEL_TOOLCHAINS")]
    toolchains: Option<PathBuf>,
}

impl DaemonProgram {
    /// Serves the daemon of greybel `version`, the version of the toolchain the program ships in.
    #[must_use]
    pub fn run(self, version: &str) -> ExitCode {
        let Some(program_folder) = self.programs.or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(PathBuf::from))
        }) else {
            eprintln!("this program's folder is unknown; give --programs");

            return ExitCode::FAILURE;
        };
        let mut access = DaemonAccess::on_port(self.port);

        if let Some(token_file) = self.token_file {
            access.token_file = token_file;
        }

        let options = NativeOptions::standard(
            access,
            (self.idle_timeout > 0).then(|| Duration::from_secs(self.idle_timeout)),
            program_folder,
            self.toolchains,
            version,
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        match LocalSet::new().block_on(&runtime, NativeDaemon::serve(options)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }
}
