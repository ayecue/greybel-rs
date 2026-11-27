use greyhack_terminal_text::{LineSplitRule, RgbaImage, TerminalImage, TerminalReport};

/// Draws terminal lines as Grey Hack's terminal window of a fixed size.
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
    pub fn render(&self, rich_lines: &[String]) -> RgbaImage {
        let report = TerminalReport::new(rich_lines, self.split_rule, self.width, self.height);

        TerminalImage::draw(report.view(), 1.0)
    }
}
