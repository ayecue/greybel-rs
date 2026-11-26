use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use greybel_toolchain::{ReleaseArchive, ToolchainLease, ToolchainStore};

use crate::protocol::host::UpdateFailure;
use crate::protocol::server::{
    ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest,
};
use crate::{ProgramLocation, ToolchainInstallMode, UpdateTarget};

pub(super) struct ProgramLocator {
    program_folder: PathBuf,
    toolchains: Option<ToolchainStore>,
    last_prune: Cell<Option<Instant>>,
}

impl ProgramLocator {
    pub(super) const IDLE_LIMIT: Duration = Duration::from_hours(30 * 24);
    const PRUNE_INTERVAL: Duration = Duration::from_hours(1);

    pub(super) const fn new(program_folder: PathBuf, toolchains: Option<ToolchainStore>) -> Self {
        Self {
            program_folder,
            toolchains,
            last_prune: Cell::new(None),
        }
    }

    pub(super) fn program_folder(&self) -> &Path {
        &self.program_folder
    }

    pub(super) fn acquire_lease(&self, version: &str) -> Option<ToolchainLease> {
        self.toolchains.as_ref()?.acquire_lease(version).ok()
    }

    pub(super) fn toolchain_folder(&self) -> Option<&Path> {
        self.toolchains.as_ref().map(ToolchainStore::folder)
    }

    pub(super) async fn locate(
        &self,
        name: &str,
        toolchain: Option<&ToolchainRequest>,
        program_folder: Option<&str>,
        install_mode: ToolchainInstallMode,
    ) -> Result<ProgramLocation, ToolchainLookupFailure> {
        let Some(request) = toolchain else {
            let folder = program_folder.map_or_else(|| self.program_folder.clone(), PathBuf::from);

            return Self::find_program_path(&folder, name)
                .map(|path| ProgramLocation {
                    path,
                    toolchain_version: None,
                })
                .ok_or_else(|| ToolchainLookupFailure::UnknownProgram {
                    program: name.to_owned(),
                    program_folder: folder.display().to_string(),
                });
        };
        let store = self
            .toolchains
            .clone()
            .ok_or_else(|| ToolchainLookupFailure::Toolchain {
                message: "the daemon installs no versions of greybel".to_owned(),
            })?;
        let version = request.version.clone();
        let requirement = request.requirement.clone();
        let toolchain = tokio::task::spawn_blocking(move || {
            let toolchain = match install_mode {
                ToolchainInstallMode::Install => {
                    store.find_or_install(&version, requirement.as_deref())?
                }
                ToolchainInstallMode::Lookup => store
                    .find(&version, requirement.as_deref())?
                    .ok_or(greybel_toolchain::ToolchainError::Absent { version })?,
            };

            if let Err(error) = store.record_use(&toolchain.version) {
                eprintln!(
                    "The use of greybel {} isn't recorded: {error}",
                    toolchain.version
                );
            }

            Ok::<_, greybel_toolchain::ToolchainError>(toolchain)
        })
        .await
        .map_err(|error| ToolchainLookupFailure::Toolchain {
            message: error.to_string(),
        })?
        .map_err(|error| ToolchainLookupFailure::Toolchain {
            message: error.to_string(),
        })?;
        let folder = toolchain
            .program
            .parent()
            .map(Path::to_owned)
            .unwrap_or_default();

        Self::find_program_path(&folder, name)
            .map(|path| ProgramLocation {
                path,
                toolchain_version: Some(toolchain.version.clone()),
            })
            .ok_or_else(|| ToolchainLookupFailure::UnknownProgram {
                program: name.to_owned(),
                program_folder: folder.display().to_string(),
            })
    }

    pub(super) async fn resolve_update_version(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
    ) -> Result<String, UpdateFailure> {
        let store = self.update_store()?;

        if let (Some(version), None) = (version, requirement) {
            return Ok(version.to_owned());
        }

        let version = version.map(str::to_owned);
        let requirement = requirement.map(str::to_owned);

        tokio::task::spawn_blocking(move || {
            let newest_version = store.fetch_newest_release();

            match (newest_version, version, requirement) {
                (Ok(newest_version), _, Some(requirement))
                    if ToolchainStore::meets(&newest_version, &requirement)? =>
                {
                    Ok(newest_version)
                }
                (_, Some(version), _) => Ok(version),
                (newest_version, None, _) => newest_version,
            }
        })
        .await
        .map_err(|error| UpdateFailure::Toolchain {
            message: error.to_string(),
        })?
        .map_err(
            |error: greybel_toolchain::ToolchainError| UpdateFailure::Toolchain {
                message: error.to_string(),
            },
        )
    }

    pub(super) async fn install_daemon(
        &self,
        version: &str,
    ) -> Result<UpdateTarget, UpdateFailure> {
        let store = self.update_store()?;
        let version = version.to_owned();
        let toolchain = tokio::task::spawn_blocking(move || store.install(&version))
            .await
            .map_err(|error| UpdateFailure::Toolchain {
                message: error.to_string(),
            })?
            .map_err(|error| UpdateFailure::Toolchain {
                message: error.to_string(),
            })?;
        let folder = toolchain
            .program
            .parent()
            .map(Path::to_owned)
            .unwrap_or_default();
        let program = Self::find_program_path(&folder, "greybel-daemon").ok_or_else(|| {
            UpdateFailure::Toolchain {
                message: format!("greybel {} has no greybel-daemon", toolchain.version),
            }
        })?;

        Ok(UpdateTarget {
            version: toolchain.version,
            program,
        })
    }

    fn update_store(&self) -> Result<ToolchainStore, UpdateFailure> {
        self.toolchains
            .clone()
            .ok_or_else(|| UpdateFailure::Unavailable {
                message: "the daemon installs no versions of greybel".to_owned(),
            })
    }

    pub(super) async fn list(&self) -> Vec<ToolchainInfo> {
        let Some(store) = self.toolchains.clone() else {
            return Vec::new();
        };

        tokio::task::spawn_blocking(move || {
            store
                .list()
                .into_iter()
                .map(|toolchain| ToolchainInfo {
                    version: toolchain.version,
                    program_path: toolchain.program.display().to_string(),
                    last_use: toolchain.last_use,
                })
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    pub(super) async fn remove(&self, version: &str) -> Result<ToolchainInfo, ToolchainFailure> {
        let store = self
            .toolchains
            .clone()
            .ok_or_else(|| ToolchainFailure::Unavailable {
                message: "the daemon installs no versions of greybel".to_owned(),
            })?;
        let version = version.to_owned();

        tokio::task::spawn_blocking(move || {
            let toolchain = store
                .list()
                .into_iter()
                .find(|toolchain| toolchain.version == version)
                .ok_or_else(|| ToolchainFailure::Absent {
                    version: version.clone(),
                })?;

            store.remove(&version).map_err(|error| match error {
                greybel_toolchain::ToolchainError::InUse { version } => {
                    ToolchainFailure::InUse { version }
                }
                error => ToolchainFailure::Unavailable {
                    message: error.to_string(),
                },
            })?;

            Ok(ToolchainInfo {
                version: toolchain.version,
                program_path: toolchain.program.display().to_string(),
                last_use: toolchain.last_use,
            })
        })
        .await
        .unwrap_or_else(|error| {
            Err(ToolchainFailure::Unavailable {
                message: error.to_string(),
            })
        })
    }

    pub(super) async fn prune(&self, exceptions: Vec<String>) {
        let now = Instant::now();

        if self
            .last_prune
            .get()
            .is_some_and(|last_prune| now.duration_since(last_prune) < Self::PRUNE_INTERVAL)
        {
            return;
        }

        self.last_prune.set(Some(now));

        if let Some(store) = self.toolchains.clone() {
            let _ = tokio::task::spawn_blocking(move || store.prune(Self::IDLE_LIMIT, &exceptions))
                .await;
        }
    }

    fn find_program_path(folder: &Path, name: &str) -> Option<PathBuf> {
        let file = if name == "greybel" {
            ReleaseArchive::PROGRAM.to_owned()
        } else {
            format!("{name}{}", std::env::consts::EXE_SUFFIX)
        };
        let path = folder.join(file);

        path.is_file().then_some(path)
    }
}
