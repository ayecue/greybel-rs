//! Client of the Greybel daemon: [`DaemonClient`] connects to a machine's daemon, starting it with a
//! [`DaemonCommand`] when none runs; [`DaemonHostClient`] updates or stops it across versions; [`ProgramLauncher`]
//! has the daemon start a program for this client and relay its channels; [`TaskReporter`] reports for a program the
//! daemon supervises, and `WorkerParameterTable` gives a web worker the parameters its host passes it.
//! [`Acknowledgement`] waits for a channel of any protocol to open.

mod acknowledgement;
#[cfg(not(target_family = "wasm"))]
mod client;
#[cfg(not(target_family = "wasm"))]
mod host;
#[cfg(not(target_family = "wasm"))]
mod incompatibility;
#[cfg(not(target_family = "wasm"))]
mod launcher;
#[cfg(feature = "web")]
mod parameters;
mod reporter;
#[cfg(not(target_family = "wasm"))]
mod start;
#[cfg(not(target_family = "wasm"))]
mod token;

pub use acknowledgement::{Ack, Acknowledgement, OpenFailure};
#[cfg(not(target_family = "wasm"))]
pub use client::{ConnectFailure, DaemonClient, RequestFailure};
#[cfg(not(target_family = "wasm"))]
pub use host::DaemonHostClient;
#[cfg(not(target_family = "wasm"))]
pub use incompatibility::{Incompatibility, UpdateRefusal};
#[cfg(not(target_family = "wasm"))]
pub use launcher::{LaunchError, ProgramConnection, ProgramLauncher, ProgramRequest};
#[cfg(feature = "web")]
pub use parameters::WorkerParameterTable;
pub use reporter::TaskReporter;
#[cfg(not(target_family = "wasm"))]
pub use start::DaemonCommand;
