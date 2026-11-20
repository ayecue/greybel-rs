//! A fake Grey Hack folder and a fixed release source for the setup and update tools.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_mcp::{ReleaseCheck, ReleaseStatus};

/// A macOS Grey Hack folder in a temporary folder, removed when dropped.
pub struct FakeGame {
    folder: PathBuf,
}

impl FakeGame {
    pub fn new(files: &[&str]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greybel-mcp-game-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));

        for file in ["Grey Hack.app/Contents/Resources/Data/Managed/.keep"]
            .iter()
            .chain(files)
        {
            let path = folder.join(file);

            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
            std::fs::write(path, "").expect("the file");
        }

        Self { folder }
    }

    pub fn path(&self) -> &Path {
        &self.folder
    }
}

impl Drop for FakeGame {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Reports `newest` as the newest release of version `current`.
#[derive(Debug)]
pub struct StaticRelease {
    pub current: &'static str,
    pub newest: &'static str,
}

impl ReleaseCheck for StaticRelease {
    fn check(&self) -> Result<ReleaseStatus, String> {
        Ok(ReleaseStatus {
            current: self.current.to_owned(),
            newest: self.newest.to_owned(),
            has_update: self.current != self.newest,
        })
    }
}
