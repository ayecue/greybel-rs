use greyhack_terminal_text::{ImageRegion, ImageTransform};
use schemars::JsonSchema;
use serde::Deserialize;

use super::OptionalText;
use crate::server::program::{ImageComparisonRequest, TerminalInspection};

/// How much `report` describes the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReportDetail {
    /// Counts of lines, rows and characters, and diagnostics on wrapping, text past the window's edges, overlapping
    /// glyphs, long lines Grey Hack split and lines scrolled out of view.
    Summary,
    /// The summary and each line's styles and layout.
    Styles,
    /// The summary and each printed line's viewport top, drawn height and row count.
    Geometry,
}

/// How screenshot and frame images appear in a result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImageDetail {
    /// Returns images as inline MCP image content.
    #[default]
    Inline,
    /// Omits inline images. `screenshot_path`, `compare_path` and `frames.folder` still save them and list their paths.
    Saved,
}

/// How `compare_image` is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ComparisonDetail {
    /// The picture on the left and the screenshot on the right, at the screenshot's height.
    #[default]
    Side,
    /// The picture scaled to the screenshot's size and each pixel's channel difference, amplified four times, with
    /// the mean difference.
    Difference,
}

/// How much terminal text a result includes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TerminalDetail {
    /// The full terminal text.
    #[default]
    Full,
    /// Only the lines that contain a letter or digit, without lines drawn only with block, box or punctuation
    /// characters, and a count of the omitted lines.
    Text,
    /// No terminal text; reports, screenshots, frames and performance still appear.
    None,
}

impl TerminalDetail {
    pub fn select_text(self, screen: &str) -> Option<String> {
        match self {
            Self::Full => Some(screen.to_owned()),
            Self::None => None,
            Self::Text => {
                let mut omitted_count = 0;
                let mut lines: Vec<&str> = screen
                    .lines()
                    .filter(|line| {
                        let is_readable = line.chars().any(char::is_alphanumeric);

                        omitted_count += usize::from(!is_readable && !line.trim().is_empty());

                        is_readable
                    })
                    .collect();
                let note = format!("({omitted_count} lines without letters or digits left out)");

                if omitted_count > 0 {
                    lines.push(&note);
                }

                Some(lines.join("\n"))
            }
        }
    }
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TerminalRequest {
    /// Terminal text in the result: `full` (default), `text` for only the lines with letters or digits, or `none`.
    /// Reports, screenshots, frames and performance are unaffected; `text` and `none` avoid large rich-text frames
    /// when only those results are wanted.
    #[serde(default)]
    pub terminal: TerminalDetail,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub struct ImageRegionRequest {
    /// Left edge in window pixels, counted from 0.
    pub x: u32,
    /// Top edge in window pixels, counted from 0.
    pub y: u32,
    /// Width in window pixels, clipped to the image.
    pub width: u32,
    /// Height in window pixels, clipped to the image.
    pub height: u32,
}

impl From<ImageRegionRequest> for ImageRegion {
    fn from(region: ImageRegionRequest) -> Self {
        Self {
            x: region.x,
            y: region.y,
            width: region.width,
            height: region.height,
        }
    }
}

/// What to add about the terminal: a report, a screenshot, or both.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectionRequest {
    #[serde(flatten)]
    pub terminal: TerminalRequest,
    /// Adds a report of the terminal: `summary`, `styles` or `geometry`.
    pub report: Option<ReportDetail>,
    /// Adds a PNG image of the terminal window, drawn with Grey Hack's fonts, colors and text rendering.
    #[serde(default)]
    pub screenshot: bool,
    /// Saves the screenshot as a PNG file at this path, relative to the current folder; implies `screenshot`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub screenshot_path: Option<String>,
    /// Image delivery: `inline` (default) or `saved`. `saved` omits inline screenshot, comparison and frame images;
    /// `screenshot_path`, `compare_path` and `frames.folder` still save them and list their paths.
    #[serde(default)]
    pub images: ImageDetail,
    /// Crops screenshots and every saved frame to this rectangle in window pixels before scaling.
    pub region: Option<ImageRegionRequest>,
    /// Integer nearest-neighbour zoom for screenshots and every saved frame: default 1, range 1–16.
    pub scale: Option<u32>,
    /// A PNG or JPEG picture to compare with the screenshot, relative to the current folder; implies `screenshot`.
    /// The result adds one comparison image, after `region` and `scale` apply to the screenshot.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_image: Option<String>,
    /// With `compare_image`: `side` (default) or `difference`.
    #[serde(default)]
    pub compare: ComparisonDetail,
    /// With `compare_image`: crops the picture to this rectangle in its own pixels before comparing, such as to cut
    /// off borders the screenshot doesn't have.
    pub compare_region: Option<ImageRegionRequest>,
    /// With `compare_image`: saves the comparison image as a PNG file at this path, relative to the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_path: Option<String>,
    /// Omits diagnostics on glyphs drawn over other glyphs and gap hints for overlay lines, those with negative
    /// line-height or vertical offsets, for layouts that overlap on purpose.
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
        self.report.is_some()
            || self.screenshot
            || self.screenshot_path.is_some()
            || self.compare_image.is_some()
    }

    pub fn into_inspection(self) -> TerminalInspection {
        let (width, height) =
            TerminalInspection::compute_window_size(self.window_width, self.window_height);

        let region = self.region.map(ImageRegion::from);

        TerminalInspection {
            terminal: self.terminal.terminal,
            report: self.report,
            screenshot: self.screenshot
                || self.screenshot_path.is_some()
                || self.compare_image.is_some(),
            screenshot_path: self.screenshot_path.map(Into::into),
            images: self.images,
            image_transform: ImageTransform::new(region, self.scale.unwrap_or(1)),
            comparison: self.compare_image.map(|path| ImageComparisonRequest {
                path: path.into(),
                detail: self.compare,
                region: self.compare_region.map(ImageRegion::from),
                output_path: self.compare_path.map(Into::into),
            }),
            has_overlap_diagnostics: !self.ignore_overlaps,
            width,
            height,
        }
    }
}
