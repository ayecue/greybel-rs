use std::sync::Arc;

use crate::{DockSide, SceneFrame, TerminalSize};

#[derive(Debug, Clone, PartialEq)]
pub struct RegionFrame {
    pub dock: DockSide,
    pub scene: Option<Arc<SceneFrame>>,
}

/// In UI pixels; the region's bar lies between the region and the text area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasRegion {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text_y: f32,
    pub text_height: f32,
}

impl Default for RegionFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl RegionFrame {
    /// UI pixels of the bar that collapses the region, between the region and the text area.
    pub const BAR_HEIGHT: f32 = 16.0;
    /// UI pixels the text area has at least: a printed line (24) and the 10 of padding the terminal places below its
    /// newest line, so that line shows complete.
    pub const MIN_TEXT_HEIGHT: f32 = 34.0;

    #[must_use]
    pub const fn new() -> Self {
        Self {
            dock: DockSide::Top,
            scene: None,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.scene.is_none()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region(&self, window: TerminalSize) -> CanvasRegion {
        self.region_for(window.width as f32, window.height as f32)
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region_for(&self, width: f32, height: f32) -> CanvasRegion {
        let Some(scene) = &self.scene else {
            return CanvasRegion {
                y: 0.0,
                width,
                height: 0.0,
                text_y: 0.0,
                text_height: height,
            };
        };
        let limit = (height - Self::MIN_TEXT_HEIGHT - Self::BAR_HEIGHT).max(0.0);
        let region_height =
            (scene.area.y as f32 + scene.area.height as f32 * scene.scale).clamp(0.0, limit);
        let text_height = (height - region_height - Self::BAR_HEIGHT).max(0.0);
        let (y, text_y) = match self.dock {
            DockSide::Top => (0.0, region_height + Self::BAR_HEIGHT),
            DockSide::Bottom => (height - region_height, 0.0),
        };

        CanvasRegion {
            y,
            width,
            height: region_height,
            text_y,
            text_height,
        }
    }
}

impl CanvasRegion {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Window sizes are positive and within the terminal size limit"
    )]
    #[must_use]
    pub fn text_size(&self) -> TerminalSize {
        TerminalSize::new(self.width.round() as u32, self.text_height.round() as u32)
    }
}
