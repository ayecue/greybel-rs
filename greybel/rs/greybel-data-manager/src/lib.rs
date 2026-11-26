//! The folders in which Greybel's programs store the user's data, which the daemon, the toolchain store and the world
//! servers share: [`DataManager`].

use std::path::PathBuf;

/// The layout of Greybel's folder in the user's data folder: `daemon` with the daemon's token files, `toolchains` with
/// the installed versions of greybel and `worlds` with the saved worlds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataManager {
    root: PathBuf,
}

impl DataManager {
    /// The environment variable naming another folder for the daemon's token files, for tests.
    pub const DAEMON_VARIABLE: &str = "GREYBEL_DAEMON_FOLDER";

    /// Greybel's folder in the user's data folder: `greybel` in `~/Library/Application Support` on macOS,
    /// `%APPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` elsewhere; `None` without a home folder.
    #[must_use]
    pub fn user() -> Option<Self> {
        let home = || std::env::var_os("HOME").map(PathBuf::from);
        let data = if cfg!(target_os = "macos") {
            home().map(|home| home.join("Library/Application Support"))
        } else if cfg!(windows) {
            std::env::var_os("APPDATA")
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
                .or_else(|| home().map(|home| home.join(".local/share")))
        };

        data.map(|data| Self::at(data.join("greybel")))
    }

    /// The user's folder, else `greybel` in the system's temporary folder.
    #[must_use]
    pub fn user_or_temporary() -> Self {
        Self::user().unwrap_or_else(|| Self::at(std::env::temp_dir().join("greybel")))
    }

    /// The layout in `root`.
    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    #[must_use]
    pub const fn root(&self) -> &PathBuf {
        &self.root
    }

    /// The daemon's token files: `GREYBEL_DAEMON_FOLDER` when set, else `daemon`.
    #[must_use]
    pub fn daemon_folder(&self) -> PathBuf {
        std::env::var_os(Self::DAEMON_VARIABLE)
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| self.root.join("daemon"), PathBuf::from)
    }

    /// The installed versions of greybel.
    #[must_use]
    pub fn toolchains_folder(&self) -> PathBuf {
        self.root.join("toolchains")
    }

    /// The saved worlds, one database per seed.
    #[must_use]
    pub fn worlds_folder(&self) -> PathBuf {
        self.root.join("worlds")
    }
}
