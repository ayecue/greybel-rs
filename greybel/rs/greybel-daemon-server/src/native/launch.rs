//! Starts a daemon process detached from the starting process, for clients that find no daemon and for a daemon that
//! an update replaces. The daemon prints its port on its first output line: a starting daemon has no daemon it could
//! report `Ready` to, as the programs it starts do.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::time::timeout;

use crate::DaemonAccess;

/// A `greybel-daemon` program with its leading arguments; `--port`, `--token-file` and `--idle-timeout` follow them.
#[derive(Clone, Debug)]
pub struct DaemonProcess {
    program: PathBuf,
    arguments: Vec<OsString>,
    idle_timeout: Duration,
}

/// A started daemon process.
#[derive(Debug)]
pub struct DaemonLaunch {
    /// File of the daemon's error output.
    pub log: PathBuf,
    pub pid: Option<u32>,
    /// The port the daemon printed once it listens; `None` when it exited or stayed silent.
    pub port: Option<u16>,
}

impl DaemonProcess {
    /// Time a started daemon has to print its port.
    const START_TIMEOUT: Duration = Duration::from_secs(10);

    /// The daemon `program` with `arguments`, stopping after `idle_timeout` without use; zero never stops it.
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        arguments: impl IntoIterator<Item = impl Into<OsString>>,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            program: program.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
            idle_timeout,
        }
    }

    #[must_use]
    pub fn program(&self) -> &std::path::Path {
        &self.program
    }

    /// Starts the daemon of `access` in a separate process group, so it continues after this process exits, and waits
    /// until it prints its port or exits. A daemon that can't bind the port because another one started at the same
    /// time exits.
    ///
    /// # Errors
    ///
    /// Returns a failure to start the program.
    pub async fn start(&self, access: &DaemonAccess) -> std::io::Result<DaemonLaunch> {
        let log = std::env::temp_dir().join(format!("greybel-daemon-{}.log", access.port));
        let stderr = std::fs::File::create(&log).map_or_else(|_| Stdio::null(), Stdio::from);
        let mut command = tokio::process::Command::new(&self.program);

        command
            .args(&self.arguments)
            .arg("--port")
            .arg(access.port.to_string())
            .arg("--token-file")
            .arg(&access.token_file)
            .arg("--idle-timeout")
            .arg(self.idle_timeout.as_secs().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(stderr);
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        {
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;

            command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        }

        let mut daemon = command.spawn()?;
        let mut line = String::new();

        if let Some(stdout) = daemon.stdout.take() {
            let _ = timeout(
                Self::START_TIMEOUT,
                BufReader::new(stdout).read_line(&mut line),
            )
            .await;
        }

        let pid = match daemon.try_wait() {
            Ok(None) => daemon.id(),
            Ok(Some(_)) | Err(_) => None,
        };

        Ok(DaemonLaunch {
            log,
            pid,
            port: line.trim().parse().ok(),
        })
    }
}
