//! Updates `greybel` from its releases on DigitalOcean Spaces, and reminds of newer versions.

mod check_record;
mod install;
mod reminder;

use greybel_mcp::{ReleaseCheck, ReleaseStatus};
use greybel_toolchain::{ReleaseFeed, ReleaseManifest};
use greyhack_setup::{Downloader, SetupResult};

pub use self::install::SelfUpdate;
pub use self::reminder::UpdateReminder;
use crate::report::Failure;

/// This program's version, and the newest release.
#[derive(Debug)]
pub struct UpdateCheck;

impl UpdateCheck {
    pub const USER_AGENT: &'static str = concat!("greybel/", env!("CARGO_PKG_VERSION"));
    pub const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    pub fn latest() -> Result<ReleaseManifest, Failure> {
        Self::read_latest().map_err(|error| Failure::new("Update error", error))
    }

    fn read_latest() -> SetupResult<ReleaseManifest> {
        let downloader = Downloader::with_user_agent(std::env::temp_dir(), Self::USER_AGENT);

        ReleaseFeed::new().latest(&downloader)
    }
}

impl ReleaseCheck for UpdateCheck {
    fn check(&self) -> Result<ReleaseStatus, String> {
        let latest = Self::read_latest().map_err(|error| error.to_string())?;

        Ok(ReleaseStatus {
            current: Self::VERSION.to_owned(),
            has_update: latest.is_newer_than(Self::VERSION),
            newest: latest.version,
        })
    }
}
