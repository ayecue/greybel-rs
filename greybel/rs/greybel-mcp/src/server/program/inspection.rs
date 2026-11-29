use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{
    ImageRegion, ImageTransform, LineSplitRule, RgbaImage, TerminalImage, TerminalReport,
};
use greyhack_terminal_video::ImageComparison;
use rmcp::model::ContentBlock;

use super::PngFile;
use crate::server::request::{ComparisonDetail, ImageDetail, ReportDetail, TerminalDetail};

pub struct ImageComparisonRequest {
    pub path: PathBuf,
    pub detail: ComparisonDetail,
    pub region: Option<ImageRegion>,
    pub output_path: Option<PathBuf>,
}

pub struct TerminalInspection {
    pub terminal: TerminalDetail,
    pub report: Option<ReportDetail>,
    pub screenshot: bool,
    pub screenshot_path: Option<PathBuf>,
    pub images: ImageDetail,
    pub image_transform: ImageTransform,
    pub comparison: Option<ImageComparisonRequest>,
    pub has_overlap_diagnostics: bool,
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

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "window dimensions are integers from 100 to 4000"
    )]
    pub fn pixel_size(&self) -> (u32, u32) {
        (self.width as u32, self.height as u32)
    }

    pub fn create_contents(
        &self,
        rich_lines: &[String],
        split_rule: LineSplitRule,
        excess_units: usize,
        game_image: Option<&Result<Vec<u8>, String>>,
    ) -> (String, Vec<ContentBlock>) {
        let mut diagnostics: Vec<String> = (excess_units > 0)
            .then(|| {
                format!(
                    "Grey Hack discarded the oldest {excess_units} characters of output printed between two \
                     terminal updates: it sends at most 160000 at once, so print less or wait between prints."
                )
            })
            .into_iter()
            .collect();

        if self.report.is_none() && !self.screenshot {
            diagnostics.extend(TerminalReport::tag_diagnostics(rich_lines, split_rule));

            return (Self::format_diagnostics_section(&diagnostics), Vec::new());
        }

        let mut report = TerminalReport::new(rich_lines, split_rule, self.width, self.height);
        let mut text = String::new();

        if !self.has_overlap_diagnostics {
            report = report.without_overlap_diagnostics();
        }

        if self.report.is_some() {
            text.push_str("\n\nSummary:\n");
            text.push_str(&report.summary());
        }

        if self.report == Some(ReportDetail::Styles) {
            text.push_str("\n\nStyles:\n");
            text.push_str(&report.styles());
        }

        if self.report == Some(ReportDetail::Geometry) {
            text.push_str("\n\nGeometry:\n");
            text.push_str(&report.geometry());
        }

        diagnostics.extend(report.diagnostics());

        let mut images = Vec::new();

        if self.screenshot {
            let screenshot = match game_image {
                Some(Ok(png)) => {
                    diagnostics.push("Screenshot drawn by Grey Hack.".to_owned());

                    RgbaImage::decode_png(png)
                        .map(|image| self.image_transform.apply(&image))
                        .map_err(|error| {
                            diagnostics.push(format!(
                                "The Grey Hack screenshot couldn't be cropped, scaled or compared: {error}"
                            ));

                            png.clone()
                        })
                }
                Some(Err(reason)) => {
                    diagnostics.push(format!("Screenshot drawn by the simulator: {reason}"));

                    Ok(self
                        .image_transform
                        .apply(&TerminalImage::draw(report.view(), 1.0)))
                }
                None => Ok(self
                    .image_transform
                    .apply(&TerminalImage::draw(report.view(), 1.0))),
            };
            let png = match &screenshot {
                Ok(image) => image.encode_png(),
                Err(png) => png.clone(),
            };

            diagnostics.extend(
                self.screenshot_path
                    .as_ref()
                    .map(|path| Self::save_png(path, "screenshot", &png)),
            );

            if self.images == ImageDetail::Inline {
                images.push(ContentBlock::image(STANDARD.encode(png), "image/png"));
            }

            if let (Some(comparison), Ok(screenshot)) = (&self.comparison, &screenshot) {
                let (notes, image) = Self::compare_images(comparison, screenshot);

                diagnostics.extend(notes);
                images.extend(image.filter(|_| self.images == ImageDetail::Inline));
            }
        }

        text.push_str(&Self::format_diagnostics_section(&diagnostics));

        (text, images)
    }

    fn compare_images(
        comparison: &ImageComparisonRequest,
        screenshot: &RgbaImage,
    ) -> (Vec<String>, Option<ContentBlock>) {
        let path =
            std::path::absolute(&comparison.path).unwrap_or_else(|_| comparison.path.clone());
        let mut notes = Vec::new();
        let reference = match ImageComparison::read_image(&path) {
            Ok(reference) => {
                notes.extend(
                    comparison
                        .region
                        .and_then(|region| Self::describe_clipped_region(region, &reference)),
                );

                ImageTransform::new(comparison.region, 1).apply(&reference)
            }
            Err(error) => {
                return (
                    vec![format!("{} couldn't be compared: {error}", path.display())],
                    None,
                );
            }
        };
        let path = match comparison.region {
            Some(region) => format!(
                "{} cropped to {}×{} px at ({}, {})",
                path.display(),
                reference.width,
                reference.height,
                region.x,
                region.y
            ),
            None => path.display().to_string(),
        };
        let images = ImageComparison::new(&reference, screenshot);
        let (note, image) = match comparison.detail {
            ComparisonDetail::Side => (
                format!(
                    "Comparison image: {path} on the left, the screenshot on the right, both {} px high.",
                    screenshot.height
                ),
                images.compose_side_by_side(),
            ),
            ComparisonDetail::Difference => {
                let difference = images.compose_difference();

                (
                    format!(
                        "Difference image: {path} scaled to the screenshot's {}×{} px; brighter pixels differ more \
                         (channel difference × 4). Mean difference {:.1}%.",
                        screenshot.width,
                        screenshot.height,
                        difference.mean * 100.0
                    ),
                    difference.image,
                )
            }
        };

        let png = image.encode_png();

        notes.push(note);

        notes.extend(
            comparison
                .output_path
                .as_ref()
                .map(|path| Self::save_png(path, "comparison image", &png)),
        );

        (
            notes,
            Some(ContentBlock::image(STANDARD.encode(png), "image/png")),
        )
    }

    fn describe_clipped_region(region: ImageRegion, reference: &RgbaImage) -> Option<String> {
        let right = u64::from(region.x) + u64::from(region.width);
        let bottom = u64::from(region.y) + u64::from(region.height);

        (right > u64::from(reference.width) || bottom > u64::from(reference.height)).then(|| {
            format!(
                "compare_region {}×{} px at ({}, {}) extends past the {}×{} px picture and was clipped to it.",
                region.width, region.height, region.x, region.y, reference.width, reference.height
            )
        })
    }

    fn save_png(path: &std::path::Path, label: &str, png: &[u8]) -> String {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| PngFile::new(path.clone()).write(png));

        match result {
            Ok(()) => format!("Saved the {label} to {}.", path.display()),
            Err(error) => format!(
                "The {label} couldn't be saved to {}: {error}",
                path.display()
            ),
        }
    }

    fn format_diagnostics_section(diagnostics: &[String]) -> String {
        if diagnostics.is_empty() {
            String::new()
        } else {
            format!("\n\nDiagnostics:\n{}", diagnostics.join("\n"))
        }
    }
}
