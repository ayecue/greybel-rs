//! Runs the `greybel` binary in isolated temporary projects populated by each test.

pub mod build;
pub mod dependency_tree;
pub mod release;
pub mod world;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Temporary test project deleted on drop, whose runs use a daemon of their own.
pub struct Project {
    pub folder: PathBuf,
    /// Port of the project's daemon, which the first run starts and which stops a few seconds after the last.
    daemon_port: String,
}

impl Project {
    /// Creates an empty project and writes each `(relative_path, contents)` file into it.
    pub fn new(files: &[(&str, &str)]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greybel-cli-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);

        std::fs::create_dir_all(&folder).expect("creates the folder");

        for (path, content) in files {
            let path = folder.join(path);

            std::fs::create_dir_all(path.parent().expect("a folder")).expect("creates the folder");
            std::fs::write(path, content).expect("writes the file");
        }

        ProgramBuild::build();

        Self {
            folder,
            daemon_port: std::net::TcpListener::bind(("127.0.0.1", 0))
                .and_then(|listener| listener.local_addr())
                .expect("a free port is found")
                .port()
                .to_string(),
        }
    }

    /// Runs `greybel` with `arguments` in the project directory and writes `input` to its stdin. Programs run in
    /// world servers of their own.
    pub fn run(&self, arguments: &[&str], input: &str) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_greybel"));

        command.env("GREYBEL_OWN_WORLD", "true");

        self.run_command(command, arguments, input)
    }

    /// Runs `greybel` like [`Project::run`], with programs in the seed's world server of the daemon, which saves its
    /// worlds in `worlds`.
    pub fn run_in_machine_world(&self, arguments: &[&str], worlds: &Path) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_greybel"));

        command
            .env_remove("GREYBEL_OWN_WORLD")
            .env("GREYBEL_WORLDS", worlds);

        self.run_command(command, arguments, "")
    }

    /// Runs `greybel` like [`Project::run`], with `url` as the release feed of the command and the daemon it starts.
    pub fn run_with_release_feed(&self, arguments: &[&str], url: &str) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_greybel"));

        command.env("GREYBEL_UPDATE_URL", url);

        self.run_command(command, arguments, "")
    }

    /// The folder of the versions that the project's daemon installs.
    pub fn toolchain_folder(&self) -> PathBuf {
        self.folder.with_extension("toolchains")
    }

    fn run_command(&self, mut command: Command, arguments: &[&str], input: &str) -> Run {
        let mut child = command
            .env("GREYBEL_DAEMON_PORT", &self.daemon_port)
            .env("GREYBEL_DAEMON_IDLE_TIMEOUT", "5")
            .env(
                "GREYBEL_DAEMON_FOLDER",
                self.folder.with_extension("daemon"),
            )
            .env(
                "GREYBEL_TOOLCHAINS",
                self.folder.with_extension("toolchains"),
            )
            .args(arguments)
            .env_remove("GREYBEL_PROFILE")
            .current_dir(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("greybel starts");

        child
            .stdin
            .take()
            .expect("an input")
            .write_all(input.as_bytes())
            .expect("writes the input");

        Run(child.wait_with_output().expect("greybel ends"))
    }

    /// The path of `path` relative to the project directory.
    pub fn path(&self, path: impl AsRef<Path>) -> PathBuf {
        self.folder.join(path)
    }

    /// Reads the file at `path` relative to the project directory.
    pub fn read(&self, path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(self.folder.join(path)).expect("reads the file")
    }

    pub fn read_manifest(&self, path: impl AsRef<Path>) -> greybel_project::Manifest {
        greybel_project::Manifest::parse(&self.read(path)).expect("a manifest")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_dir_all(self.folder.with_extension("daemon"));
    }
}

/// The programs the daemon starts for `greybel`, built beside it.
struct ProgramBuild;

impl ProgramBuild {
    /// Builds the packages of the programs once per test process.
    fn build() {
        static BUILD: std::sync::Once = std::sync::Once::new();

        BUILD.call_once(|| {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("the crate is in the workspace");
            let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
                .current_dir(workspace)
                .args([
                    "build",
                    "--quiet",
                    "--package",
                    "greybel-daemon",
                    "--package",
                    "greybel-runtime-stdio",
                    "--package",
                    "greybel-builder-stdio",
                    "--package",
                    "greyhack-world-server",
                ])
                .status()
                .expect("cargo runs");

            assert!(status.success(), "the programs build");
        });
    }
}

/// Captured exit status, stdout, and stderr from a `greybel` process.
pub struct Run(Output);

impl Run {
    pub fn success(&self) -> bool {
        self.0.status.success()
    }

    pub fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    pub fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.0.stderr).into_owned()
    }
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}\nstdout:\n{}\nstderr:\n{}",
            self.0.status,
            self.stdout(),
            self.stderr()
        )
    }
}
