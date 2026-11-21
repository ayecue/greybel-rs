use greybel_daemon_client::ProgramLauncher;
use greybel_runtime_client::RuntimeWorld;

/// Where the programs of the tools run: runtimes the launcher requests from the machine's daemon, whose simulated
/// launches run in `world`.
#[derive(Clone, Debug)]
pub struct RuntimeEnvironment {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
}
