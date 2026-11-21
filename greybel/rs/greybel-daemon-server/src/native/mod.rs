//! A machine's daemon: it listens on a loopback port that only clients with the token of its token file may use,
//! starts the programs of its program folder or of installed toolchain versions as processes, and installs versions.
//! [`DaemonProcess`] (feature `launch`) starts a daemon process, for clients and for the daemon an update replaces.

#[cfg(feature = "program")]
mod daemon;
#[cfg(feature = "launch")]
mod launch;
#[cfg(feature = "program")]
mod locator;
#[cfg(feature = "program")]
mod port_listener;
#[cfg(feature = "program")]
mod process;
#[cfg(feature = "program")]
mod process_group;
#[cfg(feature = "program")]
mod program;

#[cfg(feature = "program")]
pub use daemon::{NativeDaemon, NativeOptions, ServeError};
#[cfg(feature = "launch")]
pub use launch::{DaemonLaunch, DaemonProcess};
#[cfg(feature = "program")]
pub use program::DaemonProgram;
