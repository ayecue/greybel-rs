use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greyhack_setup::{Downloader, SetupError};
use semver::{Version, VersionReq};

use crate::index::{ToolchainIndex, ToolchainRecord};
use crate::release::{ReleaseArchive, ReleaseFeed, ReleaseVersion};

#[derive(Debug, thiserror::Error)]
pub enum ToolchainError {
    #[error("{0}")]
    Download(#[from] SetupError),
    #[error("greybel {version} has no build for {target}")]
    MissingTarget { version: String, target: String },
    #[error("\"{version}\" is not a greybel version")]
    InvalidVersion { version: String },
    #[error("\"{requirement}\" is not a version requirement: {message}")]
    InvalidRequirement {
        requirement: String,
        message: String,
    },
    #[error("greybel {version} is not installed")]
    Absent { version: String },
    #[error("greybel {version} is in use by a running program")]
    InUse { version: String },
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// An installed version of the `greybel` program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    pub version: String,
    /// The `greybel` program.
    pub program: PathBuf,
    /// Last use in seconds since the Unix epoch, as [`ToolchainStore::record_use`] records it; the install time
    /// before the first use, or the folder's modification time for a version `toolchains.json` doesn't list.
    pub last_use: u64,
}

/// A shared lock on an installed version while a program of it runs, so no process removes the version meanwhile.
/// Dropping it releases the lock; so does the end of the process.
#[derive(Debug)]
pub struct ToolchainLease {
    file: std::fs::File,
}

impl Drop for ToolchainLease {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl ToolchainLease {
    /// The version's lock file, opened for locking.
    fn open_lock(path: &Path) -> Result<std::fs::File, ToolchainError> {
        let io_failure = |source| ToolchainError::Io {
            path: path.to_owned(),
            source,
        };

        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(io_failure)?;
        }

        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(io_failure)
    }
}

/// Versions of the `greybel` program side by side, one folder each, with `toolchains.json` recording their archives'
/// SHA-256 and their last use.
#[derive(Debug, Clone)]
pub struct ToolchainStore {
    folder: PathBuf,
    feed: ReleaseFeed,
    user_agent: String,
}

/// Installs of this process, one at a time, so a second install of a version finds the first one's.
static INSTALLS: Mutex<()> = Mutex::new(());
/// Numbers the temporary files and folders of this process, so concurrent writes never share one.
static TEMPORARY_FILES: AtomicU64 = AtomicU64::new(0);

impl ToolchainStore {
    /// Folder of downloaded archives, removed after each install.
    const DOWNLOADS: &'static str = ".downloads";
    const INDEX: &'static str = "toolchains.json";
    /// Folder of the versions' lock files, outside the versions' folders so a version's folder can be removed.
    const LOCKS: &'static str = ".locks";
    /// Uses of a version less than this apart are recorded once.
    const USE_PRECISION: Duration = Duration::from_hours(1);

    /// The store in `folder` that installs from `feed`, downloading as `user_agent`.
    #[must_use]
    pub fn new(folder: PathBuf, feed: ReleaseFeed, user_agent: &str) -> Self {
        Self {
            folder,
            feed,
            user_agent: user_agent.to_owned(),
        }
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The installed versions, newest first.
    #[must_use]
    pub fn list(&self) -> Vec<Toolchain> {
        let index = self.read_index();
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut toolchains: Vec<Toolchain> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let version = entry.file_name().to_str()?.to_owned();
                let program = entry.path().join(ReleaseArchive::PROGRAM);

                (Version::parse(&version).is_ok() && program.is_file()).then(|| Toolchain {
                    last_use: index.toolchains.get(&version).map_or_else(
                        || Self::modification_time(&entry.path()),
                        |record| u64::from(record.last_use),
                    ),
                    version,
                    program,
                })
            })
            .collect();

        toolchains.sort_by(|left, right| ReleaseVersion::compare(&right.version, &left.version));

        toolchains
    }

    /// The installed `version`, else the newest installed version that meets `requirement`.
    ///
    /// # Errors
    ///
    /// Returns an invalid requirement.
    pub fn find(
        &self,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<Option<Toolchain>, ToolchainError> {
        let requirement = requirement.map(Self::requirement).transpose()?;
        let toolchains = self.list();

        if let Some(toolchain) = toolchains
            .iter()
            .find(|toolchain| toolchain.version == version)
        {
            return Ok(Some(toolchain.clone()));
        }

        Ok(requirement.and_then(|requirement| {
            toolchains.into_iter().find(|toolchain| {
                Version::parse(&toolchain.version)
                    .is_ok_and(|version| requirement.matches(&version))
            })
        }))
    }

    /// The installed `version`, else the newest installed version that meets `requirement`, else `version` installed
    /// from the feed.
    ///
    /// # Errors
    ///
    /// Returns an invalid version or requirement, and failures to install.
    pub fn find_or_install(
        &self,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<Toolchain, ToolchainError> {
        match self.find(version, requirement)? {
            Some(toolchain) => Ok(toolchain),
            None => self.install(version),
        }
    }

    /// The version of the release feed's newest release.
    ///
    /// # Errors
    ///
    /// Returns failures to read the feed.
    pub fn fetch_newest_release(&self) -> Result<String, ToolchainError> {
        let folder = self
            .folder
            .join(Self::DOWNLOADS)
            .join(format!("latest-{}", Self::temporary_suffix()));
        let release = self.feed.latest(&Downloader::with_user_agent(
            folder.clone(),
            &self.user_agent,
        ));
        let _ = std::fs::remove_dir_all(&folder);

        Ok(release?.version)
    }

    /// Whether `version` meets `requirement`, such as `^0.4`.
    ///
    /// # Errors
    ///
    /// Returns an invalid version or requirement.
    pub fn meets(version: &str, requirement: &str) -> Result<bool, ToolchainError> {
        let version_number =
            Version::parse(version).map_err(|_| ToolchainError::InvalidVersion {
                version: version.to_owned(),
            })?;

        Ok(Self::requirement(requirement)?.matches(&version_number))
    }

    /// Downloads the archive of `version` for this build's target, checks its SHA-256 and installs its program; an
    /// installed `version` is returned as it is.
    ///
    /// # Errors
    ///
    /// Returns an invalid version, download failures, a release without this target, and file system failures.
    pub fn install(&self, version: &str) -> Result<Toolchain, ToolchainError> {
        if Version::parse(version).is_err() {
            return Err(ToolchainError::InvalidVersion {
                version: version.to_owned(),
            });
        }

        let _install = INSTALLS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(toolchain) = self.find(version, None)? {
            return Ok(toolchain);
        }

        let downloads = self
            .folder
            .join(Self::DOWNLOADS)
            .join(format!("{version}-{}", Self::temporary_suffix()));
        let downloader = Downloader::with_user_agent(downloads.clone(), &self.user_agent);
        let manifest = self.feed.release(&downloader, version)?;
        let asset = manifest
            .asset()
            .ok_or_else(|| ToolchainError::MissingTarget {
                version: version.to_owned(),
                target: ReleaseFeed::TARGET.to_owned(),
            })?;
        let archive = downloader.fetch(&asset.url, "", asset.file_name(), &asset.sha256);
        let result = archive
            .map_err(ToolchainError::from)
            .and_then(|archive| self.unpack(version, &archive, &downloads));
        let _ = std::fs::remove_dir_all(&downloads);
        let toolchain = result?;

        self.update_index(|index| {
            index.toolchains.insert(
                version.to_owned(),
                ToolchainRecord {
                    sha256: Some(asset.sha256.clone()),
                    last_use: Self::to_index_time(Self::now()),
                },
            );
        })?;

        Ok(toolchain)
    }

    /// Locks the installed `version` against removal while a program of it runs.
    ///
    /// # Errors
    ///
    /// Returns a version that isn't installed or that a process removes, and failures to open its lock file.
    pub fn lease(&self, version: &str) -> Result<ToolchainLease, ToolchainError> {
        let absent = || ToolchainError::Absent {
            version: version.to_owned(),
        };

        if Version::parse(version).is_err() {
            return Err(absent());
        }

        let file = ToolchainLease::open_lock(&self.lock_path(version))?;

        file.try_lock_shared().map_err(|_| absent())?;

        if !self.folder.join(version).is_dir() {
            return Err(absent());
        }

        Ok(ToolchainLease { file })
    }

    /// Removes the installed `version` unless a process has a [`ToolchainLease`] on it.
    ///
    /// # Errors
    ///
    /// Returns a version that isn't installed or is in use, and failures to remove its folder.
    pub fn remove(&self, version: &str) -> Result<(), ToolchainError> {
        let folder = self.folder.join(version);

        if Version::parse(version).is_err() || !folder.is_dir() {
            return Err(ToolchainError::Absent {
                version: version.to_owned(),
            });
        }

        let lock = ToolchainLease::open_lock(&self.lock_path(version))?;

        lock.try_lock().map_err(|_| ToolchainError::InUse {
            version: version.to_owned(),
        })?;
        std::fs::remove_dir_all(&folder).map_err(|source| ToolchainError::Io {
            path: folder,
            source,
        })?;

        self.update_index(|index| {
            index.toolchains.remove(version);
        })
    }

    /// Records a use of `version` now; a use recorded less than [`Self::USE_PRECISION`] ago remains. A version without
    /// a record, such as one another program installed, gets one, so pruning measures from its use rather than from
    /// its folder's date.
    ///
    /// # Errors
    ///
    /// Returns failures to write `toolchains.json`.
    pub fn record_use(&self, version: &str) -> Result<(), ToolchainError> {
        let now = Self::now();
        let is_recent = self
            .read_index()
            .toolchains
            .get(version)
            .is_some_and(|record| {
                now.saturating_sub(u64::from(record.last_use)) < Self::USE_PRECISION.as_secs()
            });

        if is_recent {
            return Ok(());
        }

        self.update_index(|index| {
            index
                .toolchains
                .entry(version.to_owned())
                .and_modify(|record| record.last_use = Self::to_index_time(now))
                .or_insert_with(|| ToolchainRecord {
                    sha256: None,
                    last_use: Self::to_index_time(now),
                });
        })
    }

    /// Removes the versions without a use for `idle_limit`, except the newest, those of `exceptions` and those a process
    /// has a [`ToolchainLease`] on; returns the removed versions.
    pub fn prune(&self, idle_limit: Duration, exceptions: &[String]) -> Vec<String> {
        let limit = Self::now().saturating_sub(idle_limit.as_secs());
        let toolchains = self.list();
        let removable: Vec<String> = toolchains
            .iter()
            .skip(1)
            .filter(|toolchain| {
                toolchain.last_use < limit && !exceptions.contains(&toolchain.version)
            })
            .map(|toolchain| toolchain.version.clone())
            .collect();

        removable
            .into_iter()
            .filter(|version| self.remove(version).is_ok())
            .collect()
    }

    fn lock_path(&self, version: &str) -> PathBuf {
        self.folder
            .join(Self::LOCKS)
            .join(format!("{version}.lock"))
    }

    /// Extracts the programs of `archive` into a temporary folder in `downloads`, then moves it to `version`'s folder;
    /// when another process installed `version` meanwhile, that one is used.
    fn unpack(
        &self,
        version: &str,
        archive: &Path,
        downloads: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        let io_failure = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };
        let unpack_folder = downloads.join("toolchain");

        ReleaseArchive::extract_programs(archive, &unpack_folder).map_err(io_failure(archive))?;

        let folder = self.folder.join(version);
        let program = folder.join(ReleaseArchive::PROGRAM);

        if !program.is_file()
            && let Err(error) = std::fs::rename(&unpack_folder, &folder)
            && !program.is_file()
        {
            return Err(io_failure(&folder)(error));
        }

        Ok(Toolchain {
            version: version.to_owned(),
            program: folder.join(ReleaseArchive::PROGRAM),
            last_use: Self::now(),
        })
    }

    fn requirement(requirement: &str) -> Result<VersionReq, ToolchainError> {
        VersionReq::parse(requirement).map_err(|error| ToolchainError::InvalidRequirement {
            requirement: requirement.to_owned(),
            message: error.to_string(),
        })
    }

    fn read_index(&self) -> ToolchainIndex {
        std::fs::read_to_string(self.folder.join(Self::INDEX))
            .ok()
            .and_then(|text| ToolchainIndex::read(&text))
            .unwrap_or_default()
    }

    /// Applies `change` to `toolchains.json` atomically: writes a temporary file and renames it to the index.
    fn update_index(&self, change: impl FnOnce(&mut ToolchainIndex)) -> Result<(), ToolchainError> {
        let mut index = self.read_index();

        change(&mut index);

        let text = index.to_json();
        let temporary = self
            .folder
            .join(format!("{}.{}", Self::INDEX, Self::temporary_suffix()));
        let io_failure = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };

        std::fs::create_dir_all(&self.folder).map_err(io_failure(&self.folder))?;
        std::fs::write(&temporary, text).map_err(io_failure(&temporary))?;

        std::fs::rename(&temporary, self.folder.join(Self::INDEX)).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);

            io_failure(&self.folder.join(Self::INDEX))(error)
        })
    }

    /// A name part no other temporary file or folder of any process has: the process id and a number.
    fn temporary_suffix() -> String {
        format!(
            "{}-{}",
            std::process::id(),
            TEMPORARY_FILES.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// When `path` was modified, in seconds since the Unix epoch; for a version `toolchains.json` doesn't list.
    fn modification_time(path: &Path) -> u64 {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |time| time.as_secs())
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs())
    }

    /// `time` as `toolchains.json` writes it, a u32 until 2106.
    fn to_index_time(time: u64) -> u32 {
        u32::try_from(time).unwrap_or(u32::MAX)
    }
}
