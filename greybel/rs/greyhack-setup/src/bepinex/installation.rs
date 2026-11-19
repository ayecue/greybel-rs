use serde::Serialize;

use super::BepInExMajor;
use crate::assembly::Assembly;
use crate::game::GameLayout;

/// A BepInEx installation detected from the assemblies in `BepInEx/core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BepInExInstallation {
    pub major: BepInExMajor,
    /// The product version of its core assembly, without build metadata; empty when unreadable.
    pub version: String,
}

impl BepInExInstallation {
    #[must_use]
    pub fn detect(game: &GameLayout) -> Option<Self> {
        let core = game.bepinex_folder().join("core");

        if core.join("BepInEx.Unity.Mono.dll").is_file() {
            return Some(Self {
                major: BepInExMajor::Beta,
                version: Assembly::new(&core.join("BepInEx.Core.dll")).product_version(),
            });
        }

        let stable_core = core.join("BepInEx.dll");

        stable_core.is_file().then(|| Self {
            major: BepInExMajor::Stable,
            version: Assembly::new(&stable_core).product_version(),
        })
    }

    /// "BepInEx 5 (5.4.23.6)", or "BepInEx 5" without a version.
    #[must_use]
    pub fn description(&self) -> String {
        let major = self.major.number();

        if self.version.is_empty() {
            format!("BepInEx {major}")
        } else {
            format!("BepInEx {major} ({})", self.version)
        }
    }
}
