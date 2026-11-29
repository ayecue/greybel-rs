use std::fmt::Write as _;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{ImageTransform, LineSplitRule};
use greyhack_terminal_video::{ContactSheet, Frame, FrameRenderer, FrameSelection, FrameWindow};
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
                    (
                        format!("#{number} {:.2}s", frame.time.as_secs_f64()),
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
            if image_detail == ImageDetail::Saved {
                ", saved as PNG files"
            } else if self.config.is_separate {
                ", one image each"
            } else {
                ", in one contact sheet, row by row"
            }
        );

        for (label, _) in &cells {
            let _ = write!(text, " {label}");
        }

        for note in time_notes {
            let _ = write!(text, "\n{note}");
        }

        let renderer = self.renderer;
        let image_transform = self.image_transform;
        let is_separate = self.config.is_separate;
        let folder = self.config.folder.clone();
        let sheet_path = self.config.sheet_path.clone();
        let (file_notes, images) = tokio::task::spawn_blocking(move || {
            let cells: Vec<(String, _)> = cells
                .into_iter()
                .map(|(label, frame)| {
                    let image = renderer.render_frame(&frame);

                    (label, image_transform.apply(&image))
                })
                .collect();
            let mut notes = folder
                .as_deref()
                .map(|folder| Self::save_frames(folder, &cells))
                .unwrap_or_default();
            let sheet = (sheet_path.is_some() || !is_separate)
                .then(|| ContactSheet::new(&cells).compose().encode_png());

            if let (Some(path), Some(sheet)) = (&sheet_path, &sheet) {
                notes.push(Self::save_sheet(path, sheet));
            }

            let images = if image_detail == ImageDetail::Saved {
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
