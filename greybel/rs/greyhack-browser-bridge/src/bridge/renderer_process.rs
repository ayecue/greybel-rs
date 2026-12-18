use std::io;
use std::path::{Path, PathBuf};

use duplex_driver_process::{Process, StderrMode};

#[cfg(windows)]
pub use super::app_container::AppContainerChild;
#[cfg(unix)]
use super::environment::RendererEnvironment;
use super::event::{EVENTS, LogLevel};
use crate::RendererProgram;

pub struct RendererProcess;

impl RendererProcess {
    pub fn executable(folder: &Path) -> PathBuf {
        folder.join(format!(
            "{}{}",
            RendererProgram::EXECUTABLE,
            std::env::consts::EXE_SUFFIX
        ))
    }

    /// Killed when dropped. On Windows it starts in an AppContainer; elsewhere the renderer enters its sandbox itself.
    ///
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    #[cfg(unix)]
    pub fn spawn(folder: &Path) -> io::Result<Process> {
        duplex_driver_process::Command::new(Self::executable(folder))
            .arg(folder)
            .env_allow(RendererEnvironment::NAMES)
            .stderr(Self::stderr())
            .spawn()
    }

    /// Killed when dropped. On Windows it starts in an AppContainer; elsewhere the renderer enters its sandbox itself.
    ///
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    #[cfg(windows)]
    pub fn spawn(folder: &Path) -> io::Result<Process> {
        AppContainerChild::spawn(
            &Self::executable(folder),
            &[folder.as_os_str()],
            &[folder],
            Self::stderr(),
        )
    }

    fn stderr() -> StderrMode {
        StderrMode::lines(|line| EVENTS.log(LogLevel::Error, format!("renderer: {line}")))
    }
}
