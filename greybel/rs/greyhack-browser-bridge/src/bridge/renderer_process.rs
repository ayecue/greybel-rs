use std::path::{Path, PathBuf};

use tokio::io::{AsyncRead, AsyncWrite};

#[cfg(windows)]
pub use super::app_container::AppContainerChild as RendererChild;
#[cfg(windows)]
pub use super::app_container::AppContainerChild;
#[cfg(unix)]
use super::environment::RendererEnvironment;
use crate::RendererProgram;

#[cfg(unix)]
pub type RendererChild = tokio::process::Child;

pub struct RendererProcess {
    pub child: RendererChild,
    pub stdin: Box<dyn AsyncWrite + Unpin>,
    pub stdout: Box<dyn AsyncRead + Unpin>,
    pub stderr: Box<dyn AsyncRead + Unpin>,
}

impl RendererProcess {
    pub fn executable(folder: &Path) -> PathBuf {
        folder.join(format!(
            "{}{}",
            RendererProgram::EXECUTABLE,
            std::env::consts::EXE_SUFFIX
        ))
    }

    /// Killed when dropped. On Windows it starts in an AppContainer; elsewhere the renderer enters its sandbox itself.
    #[cfg(unix)]
    pub fn spawn(folder: &Path) -> std::io::Result<Self> {
        use std::process::Stdio;

        let mut child = tokio::process::Command::new(Self::executable(folder))
            .arg(folder)
            .env_clear()
            .envs(RendererEnvironment::variables())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(std::io::Error::other(
                "the renderer's standard streams are missing",
            ));
        };

        Ok(Self {
            child,
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
            stderr: Box::new(stderr),
        })
    }

    #[cfg(windows)]
    pub fn spawn(folder: &Path) -> std::io::Result<Self> {
        super::app_container::AppContainerChild::spawn(
            &Self::executable(folder),
            &[folder.as_os_str()],
            &[folder],
        )
    }
}
