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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    pub version: String,
    pub program: PathBuf,
    pub last_use: u64,
}

/// The OS also releases the lock when the process ends.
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
    fn open_lock(path: &Path) -> Result<std::fs::File, ToolchainError> {
        let to_io_error = |source| ToolchainError::Io {
            path: path.to_owned(),
            source,
        };

        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(to_io_error)?;
        }

        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(to_io_error)
    }
}

#[derive(Debug, Clone)]
pub struct ToolchainStore {
    folder: PathBuf,
    feed: ReleaseFeed,
    user_agent: String,
}

/// Installs of this process, one at a time, so a second install of a version finds the first one's.
static INSTALLS: Mutex<()> = Mutex::new(());
static TEMPORARY_FILES: AtomicU64 = AtomicU64::new(0);

impl ToolchainStore {
    const DOWNLOADS: &'static str = ".downloads";
    const INDEX: &'static str = "toolchains.json";
    /// Outside the versions' folders, so a version's folder can be removed.
    const LOCKS: &'static str = ".locks";
    const USE_PRECISION: Duration = Duration::from_hours(1);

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
                        || Self::read_modification_time(&entry.path()),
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

    pub fn find(
        &self,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<Option<Toolchain>, ToolchainError> {
        let requirement = requirement.map(Self::parse_requirement).transpose()?;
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

    pub fn fetch_newest_release(&self) -> Result<String, ToolchainError> {
        let folder = self
            .folder
            .join(Self::DOWNLOADS)
            .join(format!("latest-{}", Self::create_temporary_suffix()));
        let release = self.feed.fetch_latest(&Downloader::with_user_agent(
            folder.clone(),
            &self.user_agent,
        ));
        let _ = std::fs::remove_dir_all(&folder);

        Ok(release?.version)
    }

    pub fn meets(version: &str, requirement: &str) -> Result<bool, ToolchainError> {
        let version_number =
            Version::parse(version).map_err(|_| ToolchainError::InvalidVersion {
                version: version.to_owned(),
            })?;

        Ok(Self::parse_requirement(requirement)?.matches(&version_number))
    }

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
            .join(format!("{version}-{}", Self::create_temporary_suffix()));
        let downloader = Downloader::with_user_agent(downloads.clone(), &self.user_agent);
        let manifest = self.feed.fetch_release(&downloader, version)?;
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

    pub fn acquire_lease(&self, version: &str) -> Result<ToolchainLease, ToolchainError> {
        let create_absent_error = || ToolchainError::Absent {
            version: version.to_owned(),
        };

        if Version::parse(version).is_err() {
            return Err(create_absent_error());
        }

        let file = ToolchainLease::open_lock(&self.resolve_lock_path(version))?;

        file.try_lock_shared().map_err(|_| create_absent_error())?;

        if !self.folder.join(version).is_dir() {
            return Err(create_absent_error());
        }

        Ok(ToolchainLease { file })
    }

    pub fn remove(&self, version: &str) -> Result<(), ToolchainError> {
        let folder = self.folder.join(version);

        if Version::parse(version).is_err() || !folder.is_dir() {
            return Err(ToolchainError::Absent {
                version: version.to_owned(),
            });
        }

        let lock = ToolchainLease::open_lock(&self.resolve_lock_path(version))?;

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

    /// A version without a record gets one, so pruning measures from its use rather than its folder's date.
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

    fn resolve_lock_path(&self, version: &str) -> PathBuf {
        self.folder
            .join(Self::LOCKS)
            .join(format!("{version}.lock"))
    }

    fn unpack(
        &self,
        version: &str,
        archive: &Path,
        downloads: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        let to_io_error = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };
        let unpack_folder = downloads.join("toolchain");

        ReleaseArchive::extract_programs(archive, &unpack_folder).map_err(to_io_error(archive))?;

        let folder = self.folder.join(version);
        let program = folder.join(ReleaseArchive::PROGRAM);

        if !program.is_file()
            && let Err(error) = std::fs::rename(&unpack_folder, &folder)
            && !program.is_file()
        {
            return Err(to_io_error(&folder)(error));
        }

        Ok(Toolchain {
            version: version.to_owned(),
            program: folder.join(ReleaseArchive::PROGRAM),
            last_use: Self::now(),
        })
    }

    fn parse_requirement(requirement: &str) -> Result<VersionReq, ToolchainError> {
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

    fn update_index(&self, change: impl FnOnce(&mut ToolchainIndex)) -> Result<(), ToolchainError> {
        let mut index = self.read_index();

        change(&mut index);

        let text = index.to_json();
        let temporary = self.folder.join(format!(
            "{}.{}",
            Self::INDEX,
            Self::create_temporary_suffix()
        ));
        let to_io_error = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };

        std::fs::create_dir_all(&self.folder).map_err(to_io_error(&self.folder))?;
        std::fs::write(&temporary, text).map_err(to_io_error(&temporary))?;

        std::fs::rename(&temporary, self.folder.join(Self::INDEX)).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);

            to_io_error(&self.folder.join(Self::INDEX))(error)
        })
    }

    fn create_temporary_suffix() -> String {
        format!(
            "{}-{}",
            std::process::id(),
            TEMPORARY_FILES.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn read_modification_time(path: &Path) -> u64 {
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
