use crate::{Command, Response};

impl Command {
    /// `scale` of `Canvas` in UI pixels per canvas pixel times this.
    pub const SCALE_UNIT: u32 = 256;
    /// `u`, `v`, `du` and `dv` of a span in image pixels times this.
    pub const TEXTURE_UNIT: f64 = 65536.0;

    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Hello { .. } => "hello",
            Self::Size { .. } => "size",
            Self::TextSize { .. } => "text_size",
            Self::Resize { .. } => "resize",
            Self::Maximize => "maximize",
            Self::Restore => "restore",
            Self::Move { .. } => "move",
            Self::Title { .. } => "title",
            Self::Dock { .. } => "dock",
            Self::RemoveLines { .. } => "remove_lines",
            Self::ReplaceLine { .. } => "replace_line",
            Self::ScrollLock { .. } => "scroll_lock",
            Self::Palette { .. } => "palette",
            Self::Canvas { .. } => "canvas",
            Self::Frame { .. } => "frame",
            Self::Patch { .. } => "patch",
            Self::Fill { .. } => "fill",
            Self::Image { .. } => "image",
            Self::Blit { .. } => "blit",
            Self::ColumnBatch { .. } => "columns",
            Self::SpanBatch { .. } => "spans",
            Self::LineBatch { .. } => "lines",
            Self::Present { .. } => "present",
            Self::Destroy { .. } => "destroy",
            Self::KeyCapture { .. } => "key_capture",
            Self::State { .. } => "state",
        }
    }

    /// The text printed before it must be on screen first.
    #[must_use]
    pub const fn is_text_change(&self) -> bool {
        matches!(self, Self::RemoveLines { .. } | Self::ReplaceLine { .. })
    }

    #[must_use]
    pub const fn request(&self) -> Option<u32> {
        match self {
            Self::Hello { request, .. } | Self::Size { request } | Self::TextSize { request } => {
                Some(*request)
            }
            _ => None,
        }
    }
}

impl Response {
    /// The id of the request this answers; a `Snapshot` answers no single request.
    #[must_use]
    pub const fn request(&self) -> Option<u32> {
        match self {
            Self::Version { request, .. } | Self::Size { request, .. } => Some(*request),
            Self::Snapshot { .. } => None,
        }
    }
}
