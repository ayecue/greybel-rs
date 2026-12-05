use serde::Serialize;

/// In UI pixels, the unit of the scene's position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TerminalSize {
    pub width: u32,
    pub height: u32,
}

impl TerminalSize {
    pub const DEFAULT: Self = Self::new(1000, 600);
    pub const LIMIT: u32 = 4000;

    /// Clamped to 1 to 4000 per side.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width: Self::clamp(width),
            height: Self::clamp(height),
        }
    }

    #[must_use]
    pub fn format(self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    const fn clamp(value: u32) -> u32 {
        if value == 0 {
            1
        } else if value > Self::LIMIT {
            Self::LIMIT
        } else {
            value
        }
    }
}
