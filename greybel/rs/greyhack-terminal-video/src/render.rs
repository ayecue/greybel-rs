use greybel_terminal_extension::RegionFrame;
use greyhack_terminal_text::{
    LineSplitRule, RgbaImage, TerminalImage, TerminalReport, render_plain_text,
};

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
            .unwrap_or_else(|| self.render(&frame.rich_lines, &frame.region_frame))
    }

    /// Whether the frame shows no character and no scene, such as before a program's first visible print.
    #[must_use]
    pub fn is_blank(&self, frame: &Frame) -> bool {
        frame.region_frame.is_empty()
            && frame
                .rich_lines
                .iter()
                .all(|line| render_plain_text(line, self.split_rule).trim().is_empty())
    }

    #[must_use]
    pub fn render(&self, rich_lines: &[String], region_frame: &RegionFrame) -> RgbaImage {
        let report = TerminalReport::new(rich_lines, self.split_rule, self.width, self.height);

        TerminalImage::draw_with_scene(report.view(), 1.0, region_frame)
    }
}
