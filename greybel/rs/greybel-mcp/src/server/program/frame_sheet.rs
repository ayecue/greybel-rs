use std::fmt::Write as _;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{ImageTransform, LineSplitRule};
use greyhack_terminal_video::{
    ContactSheet, Frame, FrameChange, FrameRenderer, FrameSelection, FrameWindow,
};
use rmcp::model::ContentBlock;

use super::PngFile;
use crate::server::request::ImageDetail;

pub struct FrameChoice {
    total_count: usize,
    window: FrameWindow,
    frames: Vec<(String, Frame)>,
    notes: Vec<String>,
}

impl FrameChoice {
    pub fn has_game_images(&self) -> bool {
        self.frames.iter().any(|(_, frame)| frame.image.is_some())
    }
}

pub struct FrameSheetConfig {
    pub selection: FrameSelection,
    pub window: FrameWindow,
    pub is_separate: bool,
    pub is_change_report: bool,
    pub folder: Option<PathBuf>,
    pub sheet_path: Option<PathBuf>,
}

pub struct FrameSheet {
    config: FrameSheetConfig,
    renderer: FrameRenderer,
    image_transform: ImageTransform,
}

impl FrameSheet {
    pub fn new(
        config: FrameSheetConfig,
        split_rule: LineSplitRule,
        width: f32,
        height: f32,
        image_transform: ImageTransform,
    ) -> Self {
        Self {
            config,
            renderer: FrameRenderer::new(split_rule, width, height),
            image_transform,
        }
    }

    pub fn select(&self, frames: &[(usize, &Frame)]) -> FrameChoice {
        let frames = self.config.window.filter(frames);

        FrameChoice {
            total_count: frames.len(),
            window: self.config.window,
            notes: self.config.selection.describe_time_matches(&frames),
            frames: self
                .config
                .selection
                .select(&frames)
                .into_iter()
                .map(|(number, frame)| {
                    let blank = if self.renderer.is_blank(frame) {
                        " (empty)"
                    } else {
                        ""
                    };

                    (
                        format!("#{number} {:.2}s{blank}", frame.time.as_secs_f64()),
                        frame.clone(),
                    )
                })
                .collect(),
        }
    }

    pub async fn create_contents(
        &self,
        choice: FrameChoice,
        image_detail: ImageDetail,
    ) -> (String, Vec<ContentBlock>) {
        let has_game_images = choice.has_game_images();
        let FrameChoice {
            total_count,
            window,
            frames: cells,
            notes: time_notes,
        } = choice;

        if cells.is_empty() {
            let text = if window.is_open() {
                "\n\nFrames: none; no output arrived.".to_owned()
            } else {
                format!("\n\nFrames: none{}.", window.format())
            };

            return (text, Vec::new());
        }

        let source = if has_game_images {
            " drawn by Grey Hack"
        } else {
            ""
        };
        let mut text = format!(
            "\n\nFrames{source}: {} of {}{}{}:",
            cells.len(),
            total_count,
            window.format(),
            self.describe_destination(image_detail)
        );

        for (label, _) in &cells {
            let _ = write!(text, " {label}");
        }

        for note in time_notes {
            let _ = write!(text, "\n{note}");
        }

        if cells.iter().any(|(label, _)| label.ends_with(" (empty)")) {
            text.push_str(
                "\nFrames marked empty show no text and no canvas: the program had printed nothing visible yet or had \
                 cleared the terminal.",
            );
        }

        let renderer = self.renderer;
        let image_transform = self.image_transform;
        let is_separate = self.config.is_separate;
        let is_change_report = self.config.is_change_report;
        let folder = self.config.folder.clone();
        let sheet_path = self.config.sheet_path.clone();
        let (file_notes, images) = tokio::task::spawn_blocking(move || {
            let mut notes = Vec::new();
            let frame_images: Vec<(String, _, Frame)> = cells
                .into_iter()
                .map(|(label, frame)| {
                    let image = image_transform.apply(&renderer.render_frame(&frame));

                    (label, image, frame)
                })
                .collect();

            if is_change_report {
                notes.extend(Self::describe_changes(&frame_images));
            }

            let cells: Vec<(String, _)> = frame_images
                .into_iter()
                .map(|(label, image, _)| (label, image))
                .collect();

            notes.extend(
                folder
                    .as_deref()
                    .map(|folder| Self::save_frames(folder, &cells))
                    .unwrap_or_default(),
            );

            let sheet = (sheet_path.is_some() || !is_separate)
                .then(|| ContactSheet::new(&cells).compose().encode_png());

            if let (Some(path), Some(sheet)) = (&sheet_path, &sheet) {
                notes.push(Self::save_sheet(path, sheet));
            }

            let images = if image_detail == ImageDetail::Files {
                Vec::new()
            } else if is_separate {
                cells
                    .into_iter()
                    .map(|(_, image)| image.encode_png())
                    .collect()
            } else {
                sheet.into_iter().collect()
            };

            (notes, images)
        })
        .await
        .unwrap_or_default();

        for note in file_notes {
            let _ = write!(text, "\n{note}");
        }

        (
            text,
            images
                .into_iter()
                .map(|png| ContentBlock::image(STANDARD.encode(png), "image/png"))
                .collect(),
        )
    }

    fn describe_destination(&self, image_detail: ImageDetail) -> &'static str {
        let is_file = self.config.folder.is_some() || self.config.sheet_path.is_some();

        match image_detail {
            ImageDetail::Files if is_file => ", saved as PNG files",
            ImageDetail::Files => ", without images",
            ImageDetail::Inline if self.config.is_separate => ", one image each",
            ImageDetail::Inline => ", in one contact sheet, row by row",
        }
    }

    fn describe_changes(
        frames: &[(String, greyhack_terminal_text::RgbaImage, Frame)],
    ) -> Vec<String> {
        frames
            .windows(2)
            .map(|pair| {
                let [
                    (previous_label, previous_image, previous),
                    (label, image, frame),
                ] = pair
                else {
                    unreachable!("windows of two")
                };
                let Some(change) = FrameChange::measure(previous_image, image) else {
                    return format!("{previous_label} → {label}: the images differ in size.");
                };
                let rows = change.rows.map_or_else(String::new, |(first, last)| {
                    format!(", pixel rows {first}–{last}")
                });
                let is_flicker = change.pixel_count > 0
                    && frame.image.is_some()
                    && previous.image.is_some()
                    && previous.rich_lines == frame.rich_lines;

                format!(
                    "{previous_label} → {label}: {} pixels changed ({:.2}%){rows}{}",
                    change.pixel_count,
                    change.share() * 100.0,
                    if is_flicker {
                        "; same printed text, so Grey Hack drew it differently: flicker"
                    } else {
                        ""
                    }
                )
            })
            .collect()
    }

    fn save_sheet(path: &std::path::Path, png: &[u8]) -> String {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| PngFile::new(path.clone()).write(png));

        match result {
            Ok(()) => format!("Saved the contact sheet to {}.", path.display()),
            Err(error) => format!(
                "The contact sheet couldn't be saved to {}: {error}",
                path.display()
            ),
        }
    }

    fn save_frames(
        folder: &std::path::Path,
        cells: &[(String, greyhack_terminal_text::RgbaImage)],
    ) -> Vec<String> {
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());

        if let Err(error) = std::fs::create_dir_all(&folder) {
            return vec![format!(
                "Frames couldn't be saved to {}: {error}",
                folder.display()
            )];
        }

        cells
            .iter()
            .map(|(label, image)| {
                let name = label.strip_prefix('#').unwrap_or(label).replace(' ', "-");
                let path = folder.join(format!("frame-{name}.png"));

                match PngFile::new(path.clone()).write(&image.encode_png()) {
                    Ok(()) => format!("Saved frame {label} to {}.", path.display()),
                    Err(error) => format!(
                        "Frame {label} couldn't be saved to {}: {error}",
                        path.display()
                    ),
                }
            })
            .collect()
    }
}
