use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{LineSplitRule, TerminalImage, TerminalReport};
use rmcp::model::ContentBlock;

/// Terminal diagnostics and screenshot options for a run.
pub struct TerminalInspection {
    pub report: bool,
    pub screenshot: bool,
    pub width: f32,
    pub height: f32,
}

impl TerminalInspection {
    pub const DEFAULT_HEIGHT: u16 = 600;
    pub const DEFAULT_WIDTH: u16 = 1000;
    const SIZE_RANGE: (u16, u16) = (100, 4000);

    /// Window size from request values, clamped to 100–4000 pixels.
    pub fn window_size(width: Option<u16>, height: Option<u16>) -> (f32, f32) {
        let (low, high) = Self::SIZE_RANGE;
        let size =
            |value: Option<u16>, default: u16| f32::from(value.unwrap_or(default).clamp(low, high));

        (
            size(width, Self::DEFAULT_WIDTH),
            size(height, Self::DEFAULT_HEIGHT),
        )
    }

    /// Builds the run's text sections and optional screenshot, including output-limit and rich-text diagnostics.
    pub fn contents(
        &self,
        rich_lines: &[String],
        split_rule: LineSplitRule,
        excess_units: usize,
    ) -> (String, Option<ContentBlock>) {
        let mut notes: Vec<String> = (excess_units > 0)
            .then(|| {
                format!(
                    "Grey Hack discarded the oldest {excess_units} characters of output printed between two \
                     terminal updates: it sends at most 160000 at once, so print less or wait between prints."
                )
            })
            .into_iter()
            .collect();

        if !self.report && !self.screenshot {
            notes.extend(TerminalReport::tag_notes(rich_lines, split_rule));

            return (Self::notes_section(&notes), None);
        }

        let report = TerminalReport::new(rich_lines, split_rule, self.width, self.height);
        let mut text = String::new();

        if self.report {
            text.push_str("\n\nStyles:\n");
            text.push_str(&report.styles());
        }

        notes.extend(report.notes());
        text.push_str(&Self::notes_section(&notes));

        let image = self.screenshot.then(|| {
            ContentBlock::image(
                STANDARD.encode(TerminalImage::draw(report.view(), 1.0).png()),
                "image/png",
            )
        });

        (text, image)
    }

    fn notes_section(notes: &[String]) -> String {
        if notes.is_empty() {
            String::new()
        } else {
            format!("\n\nNotes:\n{}", notes.join("\n"))
        }
    }
}
