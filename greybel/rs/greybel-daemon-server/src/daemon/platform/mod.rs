//! What a [`crate::Daemon`] runs on. A machine's daemon starts processes ([`crate::NativeDaemon`]); a daemon in a
//! browser starts web workers. Every platform admits clients and starts programs; installing toolchains and replacing
//! the daemon are capabilities a platform may lack, which a request finds unavailable.

mod connection_policy;
mod launcher;
mod replacement;
mod toolchain;

pub use connection_policy::ConnectionPolicy;
use duplex_core::Driver;
use futures_util::future::LocalBoxFuture;
pub use launcher::{
    ProgramEnd, ProgramInstance, ProgramLauncher, ProgramLocation, ServiceLink, TextLine,
    TextStream,
};
pub use replacement::{DaemonReplacement, UpdateTarget};
pub use toolchain::{ToolchainInstallation, ToolchainProvider};

/// Why a platform lacks a capability, such as a daemon in a web worker, which installs no toolchains.
#[derive(Debug, Clone)]
pub struct Unavailable {
    pub message: String,
}

impl Unavailable {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

pub trait Platform: 'static {
    /// Driver of the transports to clients and programs.
    type Driver: Driver;

    fn scheduler(&self) -> <Self::Driver as Driver>::Scheduler;

    /// Milliseconds since the Unix epoch.
    fn now(&self) -> u64;

    fn connection_policy(&self) -> &dyn ConnectionPolicy;

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = Self::Driver>;

    /// The toolchain store, which a platform without one lacks.
    ///
    /// # Errors
    ///
    /// Returns why the platform has no toolchain store.
    fn toolchains(&self) -> Result<&dyn ToolchainProvider, Unavailable> {
        Err(Unavailable::new("this daemon installs no toolchains"))
    }

    /// The replacement of the daemon by another version, which a platform whose daemon can't replace itself lacks.
    ///
    /// # Errors
    ///
    /// Returns why the daemon can't replace itself.
    fn replacement(&self) -> Result<&dyn DaemonReplacement, Unavailable> {
        Err(Unavailable::new("this daemon can't replace itself"))
    }

    /// Stops accepting connections; the accepted ones stay open.
    fn close_listener(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(std::future::ready(()))
    }
}
