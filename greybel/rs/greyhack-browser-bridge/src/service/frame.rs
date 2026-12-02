use std::collections::HashMap;
use std::sync::Mutex;

/// The newest rendered image of a view in Unity's layout: BGRA rows from the bottom up, without padding.
#[derive(Default)]
struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    fresh: bool,
}

/// What [`FrameTable::copy`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCopy {
    /// No image was rendered since the last copy.
    NoNewFrame,
    NewFrame,
    /// The frame has another size than the destination; the frame remains fresh.
    SizeMismatch,
    UnknownView,
}

/// Frames the render thread writes and the game's main thread copies into textures.
pub struct FrameTable {
    frames: Mutex<HashMap<u32, Frame>>,
}

impl FrameTable {
    pub fn new() -> Self {
        Self {
            frames: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert(&self, view: u32) {
        self.lock().insert(view, Frame::default());
    }

    pub fn remove(&self, view: u32) {
        self.lock().remove(&view);
    }

    /// Stores an image whose rows start `row_length` bytes apart, top row first.
    pub fn store(&self, view: u32, width: u32, height: u32, row_length: usize, pixels: &[u8]) {
        let mut frames = self.lock();
        let Some(frame) = frames.get_mut(&view) else {
            return;
        };
        let tight_row_length = width as usize * 4;

        frame.width = width;
        frame.height = height;
        frame.pixels.clear();
        frame.pixels.reserve(tight_row_length * height as usize);

        for row in (0..height as usize).rev() {
            let start = row * row_length;

            frame
                .pixels
                .extend_from_slice(&pixels[start..start + tight_row_length]);
        }

        frame.fresh = true;
    }

    /// Copies the view's frame into `destination`, an image of `width` by `height` pixels, if it is newer than the
    /// last copy. Returns the frame's size either way.
    pub fn copy(
        &self,
        view: u32,
        destination: &mut [u8],
        width: u32,
        height: u32,
    ) -> (FrameCopy, u32, u32) {
        let mut frames = self.lock();
        let Some(frame) = frames.get_mut(&view) else {
            return (FrameCopy::UnknownView, 0, 0);
        };
        let size = (frame.width, frame.height);

        if !frame.fresh {
            return (FrameCopy::NoNewFrame, size.0, size.1);
        }

        let target = destination.get_mut(..frame.pixels.len());
        let Some(target) = target.filter(|_| size == (width, height)) else {
            return (FrameCopy::SizeMismatch, size.0, size.1);
        };

        target.copy_from_slice(&frame.pixels);
        frame.fresh = false;

        (FrameCopy::NewFrame, size.0, size.1)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Frame>> {
        self.frames
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

impl Default for FrameTable {
    fn default() -> Self {
        Self::new()
    }
}
