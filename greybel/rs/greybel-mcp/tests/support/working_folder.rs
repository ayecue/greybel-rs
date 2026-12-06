use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Requests without a source read the process's working folder, which all tests share: a test that changes it runs
/// while no other test does.
static LOCK: RwLock<()> = RwLock::new(());

pub struct WorkingFolder {
    initial: PathBuf,
    _lock: RwLockWriteGuard<'static, ()>,
}

impl WorkingFolder {
    /// Keeps the working folder as it is until the guard is dropped.
    pub fn share() -> RwLockReadGuard<'static, ()> {
        LOCK.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes `folder` the working folder until the value is dropped, also when the test fails.
    pub fn enter(folder: &Path) -> Self {
        let lock = LOCK.write().unwrap_or_else(PoisonError::into_inner);
        let initial = std::env::current_dir().expect("a working folder");

        std::env::set_current_dir(folder).expect("enters the folder");

        Self {
            initial,
            _lock: lock,
        }
    }
}

impl Drop for WorkingFolder {
    fn drop(&mut self) {
        if let Err(error) = std::env::set_current_dir(&self.initial) {
            eprintln!(
                "the working folder {} can't be restored: {error}",
                self.initial.display()
            );
        }
    }
}
