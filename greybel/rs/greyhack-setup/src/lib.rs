mod assembly;
pub mod bepinex;
#[cfg(feature = "cli")]
pub mod cli;
mod download;
mod error;
pub mod game;
pub mod hook;
mod platform;
mod setup;
mod status;

pub use self::download::Downloader;
pub use self::error::{SetupError, SetupResult};
pub use self::platform::Platform;
pub use self::setup::{BepInExSource, HookSource, Setup};
pub use self::status::{GameStatus, Readiness, SetupEvent, StatusReport, types as schema};
