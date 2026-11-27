use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{LineSplitRule, TerminalImage, TerminalReport};
use rmcp::model::ContentBlock;

use crate::server::request::ReportDetail;

pub struct TerminalInspection {
    pub report: Option<ReportDetail>,
    pub screenshot: bool,
    pub screenshot_path: Option<PathBuf>,
    pub is_overlap_noted: bool,
    pub width: f32,
    pub height: f32,
}

impl TerminalInspection {
    pub const DEFAULT_HEIGHT: u16 = 600;
    pub const DEFAULT_WIDTH: u16 = 1000;
    const SIZE_RANGE: (u16, u16) = (100, 4000);

    pub fn compute_window_size(width: Option<u16>, height: Option<u16>) -> (f32, f32) {
        let (low, high) = Self::SIZE_RANGE;
        let clamp_size =
            |value: Option<u16>, default: u16| f32::from(value.unwrap_or(default).clamp(low, high));

        (
            clamp_size(width, Self::DEFAULT_WIDTH),
            clamp_size(height, Self::DEFAULT_HEIGHT),
        )
    }

    pub fn create_contents(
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

        if self.report.is_none() && !self.screenshot {
            notes.extend(TerminalReport::tag_notes(rich_lines, split_rule));

            return (Self::format_notes_section(&notes), None);
        }

        let mut report = TerminalReport::new(rich_lines, split_rule, self.width, self.height);
        let mut text = String::new();

        if !self.is_overlap_noted {
            report = report.without_overlap_notes();
        }

        if self.report.is_some() {
            text.push_str("\n\nSummary:\n");
            text.push_str(&report.summary());
        }

        if self.report == Some(ReportDetail::Styles) {
            text.push_str("\n\nStyles:\n");
            text.push_str(&report.styles());
        }

        notes.extend(report.notes());

        let image = self.screenshot.then(|| {
            let png = TerminalImage::draw(report.view(), 1.0).encode_png();

            notes.extend(self.save_screenshot(&png));

            ContentBlock::image(STANDARD.encode(png), "image/png")
        });

        text.push_str(&Self::format_notes_section(&notes));

        (text, image)
    }

    fn save_screenshot(&self, png: &[u8]) -> Option<String> {
        let path = self.screenshot_path.as_ref()?;
        let path = std::path::absolute(path).unwrap_or_else(|_| path.clone());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, png));

        Some(match result {
            Ok(()) => format!("Saved the screenshot to {}.", path.display()),
            Err(error) => format!(
                "The screenshot couldn't be saved to {}: {error}",
                path.display()
            ),
        })
    }

    fn format_notes_section(notes: &[String]) -> String {
        if notes.is_empty() {
            String::new()
        } else {
            format!("\n\nNotes:\n{}", notes.join("\n"))
        }
    }
}
