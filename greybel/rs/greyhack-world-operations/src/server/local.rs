use duplex_core::Transport;
use duplex_driver_memory::MemoryDriver;
use duplex_scheduler::Scheduler;

use super::WorldServer;

impl WorldServer {
    #[must_use]
    pub fn connect<S: Scheduler>(&self, scheduler: S) -> Transport<MemoryDriver<S>> {
        let (program, server) = MemoryDriver::create_pair(scheduler);

        self.attach(&server);

        program
    }

    #[cfg(not(target_family = "wasm"))]
    #[must_use]
    pub fn connect_on_tokio(&self) -> Transport<MemoryDriver<duplex_scheduler::TokioScheduler>> {
        self.connect(duplex_scheduler::TokioScheduler::new())
    }
}
