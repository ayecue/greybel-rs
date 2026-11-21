//! The daemon and the programs it starts, built from the workspace's examples under the names of Greybel's programs,
//! for tests of the daemon's clients.

use std::ffi::OsString;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use greybel_daemon_client::{DaemonCommand, ProgramLauncher};
use greybel_daemon_server::DaemonAccess;

/// Examples by package, and the program name each serves as.
const EXAMPLES: [(&str, &str, &str); 4] = [
    ("greybel-daemon-server", "example-daemon", "greybel-daemon"),
    ("greybel-runtime", "stdio-runtime", "greybel-runtime"),
    ("greybel-builder", "stdio-builder", "greybel-builder"),
    (
        "greyhack-world-host",
        "world-server",
        "greyhack-world-server",
    ),
];

/// A folder with the programs, linked to their built examples.
pub struct TestProgramFolder {
    folder: PathBuf,
}

impl TestProgramFolder {
    /// Seconds without use before a test's daemon and world servers stop.
    pub const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
    /// Attempts to link a program: another test process's build removes an example while it replaces it.
    const LINK_ATTEMPTS: u32 = 50;
    /// Time between attempts to link a program.
    const LINK_RETRY: Duration = Duration::from_millis(100);

    /// The programs of this test process, built on first use.
    ///
    /// # Panics
    ///
    /// Panics when the examples don't build or can't be linked.
    pub fn get() -> &'static Self {
        static FOLDER: OnceLock<TestProgramFolder> = OnceLock::new();

        FOLDER.get_or_init(Self::build)
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The path of `program` in the folder.
    #[must_use]
    pub fn program(&self, program: &str) -> PathBuf {
        self.folder
            .join(format!("{program}{}", std::env::consts::EXE_SUFFIX))
    }

    /// A launcher whose daemon, started on first use, listens on a free port with its token file in this process's
    /// folder and starts the programs of [`Self::folder`].
    ///
    /// # Panics
    ///
    /// Panics when no free port can be found.
    #[must_use]
    pub fn launcher(&self) -> ProgramLauncher {
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port();
        let access = DaemonAccess {
            port,
            token_file: self.folder.join(format!("{port}.token")),
        };

        ProgramLauncher::new(
            access,
            DaemonCommand::new(
                self.program("greybel-daemon"),
                [
                    OsString::from("--toolchains"),
                    self.folder.join("toolchains").into_os_string(),
                ],
                Self::IDLE_TIMEOUT,
            ),
            self.folder.clone(),
        )
    }

    fn build() -> Self {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the crate is in the workspace");
        let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));

        command
            .current_dir(workspace)
            .args(["build", "--quiet", "--message-format=json"]);

        for (package, example, _) in EXAMPLES {
            command.args(["--package", package, "--example", example]);
        }

        let output = command.output().expect("cargo runs");

        assert!(
            output.status.success(),
            "the examples build: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let folder =
            std::env::temp_dir().join(format!("greybel-test-programs-{}", std::process::id()));

        std::fs::create_dir_all(&folder).expect("the programs folder is created");

        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            let Some(executable) = message["executable"].as_str() else {
                continue;
            };
            let Some((_, _, program)) = EXAMPLES.iter().find(|(_, example, _)| {
                Path::new(executable)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    == Some(example)
            }) else {
                continue;
            };
            let link = folder.join(format!("{program}{}", std::env::consts::EXE_SUFFIX));
            let _ = std::fs::remove_file(&link);

            Self::link(Path::new(executable), &link);
        }

        Self { folder }
    }

    /// Hard-links `link` to `executable`, so it remains while other test processes' builds replace the examples;
    /// retries while such a build briefly removed it, and copies where hard links fail.
    fn link(executable: &Path, link: &Path) {
        for _ in 0..Self::LINK_ATTEMPTS {
            if std::fs::hard_link(executable, link).is_ok()
                || std::fs::copy(executable, link).is_ok()
            {
                return;
            }

            std::thread::sleep(Self::LINK_RETRY);
        }

        panic!("{} can't be linked", executable.display());
    }
}
