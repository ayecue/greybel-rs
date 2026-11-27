use schemars::JsonSchema;
use serde::Deserialize;

use super::OptionalText;
use crate::server::program::TerminalInspection;

/// How much `report` describes the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReportDetail {
    /// Counts of lines, rows and characters, and notes on wrapping, text past the window's edges, overlapping
    /// glyphs, long lines Grey Hack split and lines scrolled out of view.
    Summary,
    /// The summary and each line's styles and layout.
    Styles,
}

/// What to add about the terminal: a report, a screenshot, or both.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectionRequest {
    /// Adds a report of the terminal: `summary` or `styles`.
    pub report: Option<ReportDetail>,
    /// Adds a PNG image of the terminal window, drawn with Grey Hack's fonts, colors and text rendering.
    #[serde(default)]
    pub screenshot: bool,
    /// Saves the screenshot as a PNG file at this path, relative to the current folder; implies `screenshot`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub screenshot_path: Option<String>,
    /// Leaves out notes on glyphs drawn over other glyphs, for layouts that overlap on purpose.
    #[serde(default)]
    pub ignore_overlaps: bool,
    /// Terminal window width in pixels for `report` and `screenshot`: default 1000, from 100 to 4000.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels for `report` and `screenshot`: default 600, from 100 to 4000. The window
    /// shows the end of the output.
    pub window_height: Option<u16>,
}

impl InspectionRequest {
    pub fn is_requested(&self) -> bool {
        self.report.is_some() || self.screenshot || self.screenshot_path.is_some()
    }

    pub fn into_inspection(self) -> TerminalInspection {
        let (width, height) =
            TerminalInspection::compute_window_size(self.window_width, self.window_height);

        TerminalInspection {
            report: self.report,
            screenshot: self.screenshot || self.screenshot_path.is_some(),
            screenshot_path: self.screenshot_path.map(Into::into),
            is_overlap_noted: !self.ignore_overlaps,
            width,
            height,
        }
    }
}
