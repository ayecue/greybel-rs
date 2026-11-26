//! The Greybel daemon (feature `program`), which starts, supervises, relays and stops the programs of Greybel's apps,
//! and its protocols (feature `protocol`): the daemon protocol between clients and the daemon, and the task protocol
//! between the daemon and its programs. [`Daemon`] is the daemon over a [`Platform`]; [`NativeDaemon`] serves it on a
//! machine's loopback port and starts programs as processes, `WebDaemon` (feature `web`) in a web worker, whose host
//! starts programs as web workers.

mod access;
#[cfg(feature = "program")]
mod daemon;
#[cfg(all(
    any(feature = "program", feature = "launch"),
    not(target_family = "wasm")
))]
mod native;
pub mod protocol;
#[cfg(all(feature = "web", target_family = "wasm"))]
mod web;

pub use access::DaemonAccess;
#[cfg(feature = "program")]
pub use daemon::{
    ConnectionPolicy, Daemon, DaemonReplacement, Platform, ProgramEnd, ProgramInstance,
    ProgramLauncher, ProgramLocation, ServiceLink, TextLine, TextStream, ToolchainInstallation,
    ToolchainProvider, Unavailable, UpdateTarget,
};
#[cfg(all(feature = "launch", not(target_family = "wasm")))]
pub use native::{DaemonLaunch, DaemonProcess};
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use native::{DaemonProgram, NativeDaemon, NativeOptions, ServeError};
#[cfg(all(feature = "web", target_family = "wasm"))]
pub use web::WebDaemon;

/// Time without connections and running tasks before a daemon stops, unless it is started with another: the daemon
/// protocol's `DEFAULT_IDLE_TIMEOUT_SECONDS`.
pub const DAEMON_IDLE_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(protocol::client::DEFAULT_IDLE_TIMEOUT_SECONDS as u64);

/// Environment variable that marks a program the daemon supervises: its value is the task id, and the program's
/// standard input and output carry the task protocol.
pub const TASK_VARIABLE: &str = "GREYBEL_TASK";
