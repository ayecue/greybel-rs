use std::fmt;

/// Warning that Grey Hack's message hook version differs from this build's target version.
pub struct HookVersionWarning {
    pub version: String,
    pub target_version: String,
}

impl fmt::Display for HookVersionWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Warning: Grey Hack's message hook is version {}, and this Greybel uses {}; the game_setup tool's `install_hook` updates it.",
            self.version, self.target_version
        )
    }
}
