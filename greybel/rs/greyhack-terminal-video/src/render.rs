use greybel_terminal_extension::CanvasScene;
use greyhack_terminal_text::{LineSplitRule, RgbaImage, TerminalImage, TerminalReport};

use crate::Frame;

#[derive(Debug, Clone, Copy)]
pub struct FrameRenderer {
    split_rule: LineSplitRule,
    width: f32,
    height: f32,
}

impl FrameRenderer {
    #[must_use]
    pub const fn new(split_rule: LineSplitRule, width: f32, height: f32) -> Self {
        Self {
            split_rule,
            width,
            height,
        }
    }

    #[must_use]
    pub fn render_frame(&self, frame: &Frame) -> RgbaImage {
        frame
            .image
            .clone()
            .unwrap_or_else(|| self.render(&frame.rich_lines, &frame.canvas_scene))
    }

    #[must_use]
    pub fn render(&self, rich_lines: &[String], canvas_scene: &CanvasScene) -> RgbaImage {
        let report = TerminalReport::new(rich_lines, self.split_rule, self.width, self.height);

        TerminalImage::draw_with_scene(report.view(), 1.0, canvas_scene)
    }
}
