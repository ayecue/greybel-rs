use std::ffi::OsString;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use greybel_daemon_client::{DaemonCommand, ProgramLauncher};
use greybel_daemon_server::DaemonAccess;

use crate::examples::ExampleFolder;

pub struct TestProgramFolder {
    examples: &'static ExampleFolder,
}

impl TestProgramFolder {
    pub const IDLE_TIMEOUT: Duration = Duration::from_secs(20);

    pub fn instance() -> &'static Self {
        static FOLDER: OnceLock<TestProgramFolder> = OnceLock::new();

        FOLDER.get_or_init(Self::build)
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        self.examples.folder()
    }

    #[must_use]
    pub fn program(&self, program: &str) -> PathBuf {
        self.examples.program(program)
    }

    #[must_use]
    pub fn launcher(&self) -> ProgramLauncher {
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port();
        let access = DaemonAccess {
            port,
            token_file: self.examples.process_folder().join(format!("{port}.token")),
        };

        ProgramLauncher::new(
            access,
            DaemonCommand::new(
                self.program("greybel-daemon"),
                [
                    OsString::from("--toolchains"),
                    self.examples
                        .process_folder()
                        .join("toolchains")
                        .into_os_string(),
                ],
                Self::IDLE_TIMEOUT,
            ),
            self.folder().to_owned(),
        )
    }

    fn build() -> Self {
        Self {
            examples: ExampleFolder::instance(),
        }
    }
}
