use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::LineSplitRule;
use greyhack_terminal_video::{ContactSheet, Frame, FrameRenderer, FrameSelection};
use rmcp::model::ContentBlock;

/// Frames chosen from `count` recorded ones, with labels such as `#14 3.52s`.
pub struct FrameChoice {
    count: usize,
    frames: Vec<(String, Vec<String>)>,
}

/// Images of cells frames: one contact sheet, or one image each.
pub struct FrameSheet {
    pub selection: FrameSelection,
    pub is_separate: bool,
    pub renderer: FrameRenderer,
}

impl FrameSheet {
    pub fn new(
        selection: FrameSelection,
        is_separate: bool,
        split_rule: LineSplitRule,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            selection,
            is_separate,
            renderer: FrameRenderer::new(split_rule, width, height),
        }
    }

    /// The cells frames, each with its label and terminal lines.
    pub fn select(&self, frames: &[(usize, &Frame)]) -> FrameChoice {
        FrameChoice {
            count: frames.len(),
            frames: self
                .selection
                .select(frames)
                .into_iter()
                .map(|(number, frame)| {
                    (
                        format!("#{number} {:.2}s", frame.time.as_secs_f64()),
                        frame.rich_lines.clone(),
                    )
                })
                .collect(),
        }
    }

    /// The text names the frames shown, in the order of the images or of the sheet's cells, row by row.
    pub async fn create_contents(&self, selection: FrameChoice) -> (String, Vec<ContentBlock>) {
        let FrameChoice {
            count,
            frames: cells,
        } = selection;

        if cells.is_empty() {
            return (
                "\n\nFrames: none; no output arrived.".to_owned(),
                Vec::new(),
            );
        }

        let mut text = format!(
            "\n\nFrames: {} of {}{}:",
            cells.len(),
            count,
            if self.is_separate {
                ", one image each"
            } else {
                ", in one contact sheet, row by row"
            }
        );

        for (label, _) in &cells {
            let _ = write!(text, " {label}");
        }

        let renderer = self.renderer;
        let is_separate = self.is_separate;
        let images = tokio::task::spawn_blocking(move || {
            let cells: Vec<(String, _)> = cells
                .into_iter()
                .map(|(label, lines)| (label, renderer.render(&lines)))
                .collect();

            if is_separate {
                cells
                    .into_iter()
                    .map(|(_, image)| image.encode_png())
                    .collect()
            } else {
                vec![ContactSheet::compose(&cells).encode_png()]
            }
        })
        .await
        .unwrap_or_default();

        (
            text,
            images
                .into_iter()
                .map(|png| ContentBlock::image(STANDARD.encode(png), "image/png"))
                .collect(),
        )
    }
}
