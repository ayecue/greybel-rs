use std::future::Future;
use std::io;

use tokio::runtime::Runtime;
use tokio::task::LocalSet;

/// The current-thread Tokio runtime, with reactor and timer for the daemon and Grey Hack's message hook, and the local
/// task set that the commands run their futures on. `main` creates one for the command it runs.
pub struct CommandRuntime {
    runtime: Runtime,
    local_set: LocalSet,
}

impl CommandRuntime {
    /// # Errors
    ///
    /// Returns why the operating system refused the runtime's reactor or timer.
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
            local_set: LocalSet::new(),
        })
    }

    /// Runs `future` to completion, with the tasks it spawns locally.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.local_set.block_on(&self.runtime, future)
    }
}
