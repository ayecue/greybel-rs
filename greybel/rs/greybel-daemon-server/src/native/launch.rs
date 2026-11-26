use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::time::timeout;

use crate::DaemonAccess;

#[derive(Clone, Debug)]
pub struct DaemonProcess {
    program: PathBuf,
    arguments: Vec<OsString>,
    idle_timeout: Duration,
}

#[derive(Debug)]
pub struct DaemonLaunch {
    pub log: PathBuf,
    pub pid: Option<u32>,
    pub port: Option<u16>,
}

impl DaemonProcess {
    const START_TIMEOUT: Duration = Duration::from_secs(10);

    /// A zero `idle_timeout` never stops the daemon.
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

    /// A Windows child inherits every inheritable handle, so the daemon would own a copy of this process's
    /// standard streams until it exits, and a reader of them would wait for the daemon instead of this process.
    #[cfg(windows)]
    #[allow(unsafe_code)]
    fn disable_standard_stream_inheritance() {
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        use windows_sys::Win32::System::Console::{
            GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        };

        for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: `GetStdHandle` returns this process's handle or null, and clearing the flag only changes what
            // children inherit.
            unsafe {
                let handle = GetStdHandle(stream);

                if !handle.is_null() {
                    SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
                }
            }
        }
    }

    #[must_use]
    pub fn program(&self) -> &std::path::Path {
        &self.program
    }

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

        #[cfg(windows)]
        Self::disable_standard_stream_inheritance();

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
