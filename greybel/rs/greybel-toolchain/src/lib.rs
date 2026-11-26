//! Greybel's releases on DigitalOcean Spaces and a store of side-by-side installed versions of the `greybel` program,
//! from which the daemon starts programs.

mod index;
mod release;
mod store;

pub use release::{ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest, ReleaseVersion};
pub use store::{Toolchain, ToolchainError, ToolchainLease, ToolchainStore};
