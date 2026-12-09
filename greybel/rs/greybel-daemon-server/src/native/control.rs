use std::path::Path;

use super::launch::DaemonProcess;
use crate::DaemonAccess;

/// Implemented by `greybel-daemon-client` through the daemon-host protocol; that crate depends on this one.
pub trait DaemonControl {
    fn start(&self, access: &DaemonAccess, process: DaemonProcess) -> Result<(u32, bool), String>;
    /// Waits for tasks to end before closing the connection.
    fn stop(&self, access: &DaemonAccess) -> Result<bool, String>;
    /// Only daemons using `toolchain_folder` are selected.
    fn stop_version(&self, folder: &Path, version: &str, toolchain_folder: &Path) -> Vec<u16>;
}
