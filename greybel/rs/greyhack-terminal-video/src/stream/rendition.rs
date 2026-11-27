use std::sync::Arc;

use greyhack_terminal_text::RgbaImage;
use jpeg_encoder::{ColorType, Encoder};
use tokio::sync::watch;

use crate::yuv::YuvImage;
use crate::{Frame, FrameRenderer};

/// One frame, drawn and encoded once for every connection.
pub(super) struct Rendition {
    pub image: RgbaImage,
    pub jpeg: Vec<u8>,
    pub yuv: YuvImage,
}

#[derive(Clone)]
pub(super) struct RenditionState {
    pub rendition: Arc<Rendition>,
    /// The program ended: no frame follows this one.
    pub is_final: bool,
}

impl Rendition {
    const JPEG_QUALITY: u8 = 85;

    pub(super) async fn render(renderer: FrameRenderer, rich_lines: &[String]) -> Self {
        let rich_lines = rich_lines.to_vec();

        tokio::task::spawn_blocking(move || Self::encode(renderer.render(&rich_lines)))
            .await
            .expect("drawing a frame doesn't panic")
    }

    fn encode(image: RgbaImage) -> Self {
        let mut jpeg = Vec::new();
        let width = u16::try_from(image.width).unwrap_or(u16::MAX);
        let height = u16::try_from(image.height).unwrap_or(u16::MAX);
        let _ = Encoder::new(&mut jpeg, Self::JPEG_QUALITY).encode(
            &image.rgba,
            width,
            height,
            ColorType::Rgba,
        );
        let yuv = YuvImage::from_rgba(&image);

        Self { image, jpeg, yuv }
    }

    /// Draws each new frame of `frames`, skipping those that arrive while one is in progress, until the feed closes.
    pub(super) async fn follow(
        renderer: FrameRenderer,
        mut frames: watch::Receiver<Option<Arc<Frame>>>,
        renditions: watch::Sender<RenditionState>,
    ) {
        let mut last_frame: Option<Arc<Frame>> = None;

        loop {
            let is_open = frames.changed().await.is_ok();
            let frame = frames.borrow_and_update().clone();

            if let Some(frame) = frame.filter(|frame| {
                last_frame
                    .as_ref()
                    .is_none_or(|last| !Arc::ptr_eq(last, frame))
            }) {
                let rendition = Self::render(renderer, &frame.rich_lines).await;

                last_frame = Some(frame);
                renditions.send_replace(RenditionState {
                    rendition: Arc::new(rendition),
                    is_final: !is_open,
                });
            } else if !is_open {
                renditions.send_modify(|state| state.is_final = true);
            }

            if !is_open {
                return;
            }
        }
    }
}
