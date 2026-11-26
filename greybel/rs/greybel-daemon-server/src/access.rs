use std::io;
use std::path::PathBuf;

use greybel_data_manager::DataManager;

/// Where the daemon listens and the file with the token a client opens connections with. Only the user can read the
/// file, so other users of the machine can't make the daemon start programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonAccess {
    pub port: u16,
    pub token_file: PathBuf,
}

impl DaemonAccess {
    /// Port the daemon of a machine listens on: the daemon protocol's `DEFAULT_PORT`.
    pub const DEFAULT_PORT: u16 = crate::protocol::client::DEFAULT_PORT;

    /// The daemon on `port` with its token file `<port>.token` in [`DataManager::daemon_folder`] of the user's data
    /// folder, else of the system's temporary folder.
    #[must_use]
    pub fn on_port(port: u16) -> Self {
        Self {
            port,
            token_file: DataManager::user_or_temporary()
                .daemon_folder()
                .join(format!("{port}.token")),
        }
    }

    /// The token of the token file.
    ///
    /// # Errors
    ///
    /// Returns the error of reading the file.
    pub fn read_token(&self) -> io::Result<String> {
        std::fs::read_to_string(&self.token_file).map(|token| token.trim().to_owned())
    }

    #[cfg(all(feature = "program", not(target_family = "wasm")))]
    /// Writes a new random token into the token file, readable only by the user, and returns it.
    ///
    /// # Errors
    ///
    /// Returns the error of creating the folder or writing the file.
    pub fn write_token(&self) -> io::Result<String> {
        use std::fmt::Write as _;

        let token = duplex_tokio::generate_random_bytes()
            .iter()
            .chain(duplex_tokio::generate_random_bytes().iter())
            .fold(String::with_capacity(64), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            });

        self.store_token(&token)?;

        Ok(token)
    }

    #[cfg(all(feature = "program", not(target_family = "wasm")))]
    /// Replaces the token file with `token`, readable only by the daemon's user.
    ///
    /// # Errors
    ///
    /// Returns failures to create the folder or write the file.
    pub fn store_token(&self, token: &str) -> io::Result<()> {
        if let Some(folder) = self.token_file.parent() {
            std::fs::create_dir_all(folder)?;
        }

        let temporary = self
            .token_file
            .with_extension(format!("token.{}", std::process::id()));

        Self::write_private(&temporary, token)?;

        std::fs::rename(&temporary, &self.token_file)
    }

    #[cfg(all(feature = "program", unix))]
    fn write_private(path: &std::path::Path, token: &str) -> io::Result<()> {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt;

        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?
            .write_all(token.as_bytes())
    }

    #[cfg(all(feature = "program", windows))]
    /// On Windows the data folder belongs to the user.
    fn write_private(path: &std::path::Path, token: &str) -> io::Result<()> {
        std::fs::write(path, token)
    }
}
