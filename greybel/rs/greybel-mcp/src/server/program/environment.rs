use greybel_daemon_client::ProgramLauncher;
use greybel_runtime_client::RuntimeWorld;

#[derive(Clone, Debug)]
pub struct RuntimeEnvironment {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
}
