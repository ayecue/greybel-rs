use std::path::{Path, PathBuf};

use greybel_toolchain::{ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest};
use greyhack_setup::Downloader;

use crate::report::Failure;

/// Replaces the running `greybel` and the programs beside it, such as `greybel-daemon`, with those in a release's
/// archive for this build's Rust target.
pub struct SelfUpdate {
    folder: PathBuf,
}

impl SelfUpdate {
    /// Creates a self-update whose temporary folder is removed on drop.
    pub fn new() -> Self {
        Self {
            folder: std::env::temp_dir().join(format!("greybel-update-{}", std::process::id())),
        }
    }

    /// The archive of `release` for [`ReleaseFeed::TARGET`].
    pub fn asset(release: &ReleaseManifest) -> Result<&ReleaseAsset, Failure> {
        release.asset().ok_or_else(|| {
            Failure::new(
                "Update error",
                format!(
                    "greybel {} has no build for {}. Download a release from https://github.com/ayecue/greybel-rs/releases.",
                    release.version,
                    ReleaseFeed::TARGET
                ),
            )
        })
    }

    /// Downloads `asset`, checks its SHA-256 and replaces the running program and the programs beside it with those
    /// in it.
    pub fn install(&self, asset: &ReleaseAsset, user_agent: &str) -> Result<(), Failure> {
        let failure = |message: String| Failure::new("Update error", message);
        let file_name = asset.file_name();
        let archive = Downloader::with_user_agent(self.folder.clone(), user_agent)
            .fetch(&asset.url, "", file_name, &asset.sha256)
            .map_err(|error| failure(error.to_string()))?;
        let programs = self.folder.join("programs");

        ReleaseArchive::extract_programs(&archive, &programs)
            .map_err(|error| failure(format!("{}: {error}", archive.display())))?;

        let companions = CompanionSwap::stage(&programs).map_err(|error| {
            failure(format!(
                "Couldn't copy the programs beside greybel: {error}. Nothing was replaced."
            ))
        })?;

        companions.swap().map_err(|error| {
            failure(format!(
                "Couldn't replace the programs beside greybel: {error}. The previous ones were restored; download {} and replace them yourself.",
                asset.url
            ))
        })?;

        if let Err(error) = self_replace::self_replace(programs.join(ReleaseArchive::PROGRAM)) {
            let current = std::env::current_exe()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|_| "greybel".to_owned());

            companions.restore();

            return Err(failure(format!(
                "Couldn't replace {current}: {error}. The previous programs were restored; download {} and replace them yourself.",
                asset.url
            )));
        }

        companions.finish();

        Ok(())
    }
}

/// The programs of a release but `greybel`, copied beside the running program before any replaces its old version,
/// so a failure restores the previous set: each old program is renamed to `.<name>.old` until the update succeeds. A
/// running program retains its file until it ends, so its next start is the new version.
struct CompanionSwap {
    /// Each program beside `greybel`, its copy and the name its old version moves to.
    programs: Vec<CompanionProgram>,
}

struct CompanionProgram {
    target: PathBuf,
    copy: PathBuf,
    old: PathBuf,
}

impl CompanionSwap {
    /// Copies each program of `programs` but `greybel` beside the running program; on a failure removes the copies.
    fn stage(programs: &Path) -> std::io::Result<Self> {
        let folder = std::env::current_exe()?
            .parent()
            .map(PathBuf::from)
            .ok_or_else(|| std::io::Error::other("greybel has no folder"))?;
        let mut swap = Self {
            programs: Vec::new(),
        };

        for entry in std::fs::read_dir(programs)? {
            let entry = entry?;
            let name = entry.file_name();

            if name == ReleaseArchive::PROGRAM {
                continue;
            }

            let name = name.to_string_lossy();
            let program = CompanionProgram {
                target: folder.join(&*name),
                copy: folder.join(format!(".{name}.update")),
                old: folder.join(format!(".{name}.old")),
            };

            if let Err(error) = std::fs::copy(entry.path(), &program.copy) {
                swap.discard();

                return Err(error);
            }

            swap.programs.push(program);
        }

        Ok(swap)
    }

    /// Moves each old program aside and its copy in its place; on a failure restores the old ones.
    fn swap(&self) -> std::io::Result<()> {
        for (index, program) in self.programs.iter().enumerate() {
            let result = Self::move_aside(program)
                .and_then(|()| std::fs::rename(&program.copy, &program.target));

            if let Err(error) = result {
                for program in &self.programs[..=index] {
                    Self::move_back(program);
                }

                self.discard();

                return Err(error);
            }
        }

        Ok(())
    }

    /// Puts the old programs back.
    fn restore(&self) {
        for program in &self.programs {
            Self::move_back(program);
        }
    }

    /// Removes the old programs; on Windows a running one can't be removed, so the next update replaces it.
    fn finish(&self) {
        for program in &self.programs {
            let _ = std::fs::remove_file(&program.old);
        }
    }

    fn move_aside(program: &CompanionProgram) -> std::io::Result<()> {
        if program.target.exists() {
            std::fs::rename(&program.target, &program.old)
        } else {
            Ok(())
        }
    }

    fn move_back(program: &CompanionProgram) {
        if program.old.exists() {
            let _ = std::fs::rename(&program.old, &program.target);
        }
    }

    fn discard(&self) {
        for program in &self.programs {
            let _ = std::fs::remove_file(&program.copy);
        }
    }
}

impl Drop for SelfUpdate {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
