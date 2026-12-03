use crate::Command;

include!(concat!(env!("OUT_DIR"), "/drawing.rs"));

impl Command {
    /// Command names by variant index, as failures and logs show them.
    const NAMES: [&'static str; 28] = [
        "hello",
        "size",
        "text_size",
        "resize",
        "maximize",
        "restore",
        "move",
        "title",
        "dock",
        "remove_lines",
        "replace_line",
        "scroll_lock",
        "palette",
        "canvas",
        "frame",
        "patch",
        "fill",
        "image",
        "blit",
        "columns",
        "spans",
        "lines",
        "show",
        "destroy",
        "begin",
        "commit",
        "light_table",
        "shading",
    ];
    /// `scale` of `Canvas` in UI pixels per canvas pixel times this.
    pub const SCALE_UNIT: u32 = 256;
    /// `u`, `v`, `du` and `dv` of a span in image pixels times this.
    pub const TEXTURE_UNIT: f64 = 65536.0;

    /// The variant index the command's line carries.
    #[must_use]
    pub const fn index(&self) -> u32 {
        match self {
            Self::Hello { .. } => 0,
            Self::Size { .. } => 1,
            Self::TextSize { .. } => 2,
            Self::Resize { .. } => 3,
            Self::Maximize => 4,
            Self::Restore => 5,
            Self::Move { .. } => 6,
            Self::Title { .. } => 7,
            Self::Dock { .. } => 8,
            Self::RemoveLines { .. } => 9,
            Self::ReplaceLine { .. } => 10,
            Self::ScrollLock { .. } => 11,
            Self::Palette { .. } => 12,
            Self::Canvas { .. } => 13,
            Self::Frame { .. } => 14,
            Self::Patch { .. } => 15,
            Self::Fill { .. } => 16,
            Self::Image { .. } => 17,
            Self::Blit { .. } => 18,
            Self::ColumnBatch { .. } => 19,
            Self::SpanBatch { .. } => 20,
            Self::LineBatch { .. } => 21,
            Self::Show { .. } => 22,
            Self::Destroy { .. } => 23,
            Self::Begin { .. } => 24,
            Self::Commit { .. } => 25,
            Self::LightTable { .. } => 26,
            Self::Shading { .. } => 27,
        }
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        Self::NAMES[self.index() as usize]
    }

    /// The name of the command of variant index `index`.
    #[must_use]
    pub fn find_name(index: u32) -> Option<&'static str> {
        usize::try_from(index)
            .ok()
            .and_then(|index| Self::NAMES.get(index).copied())
    }

    /// The text printed before it must be on screen first.
    #[must_use]
    pub const fn is_text_change(&self) -> bool {
        matches!(self, Self::RemoveLines { .. } | Self::ReplaceLine { .. })
    }

    /// Bytes of the command's lists while a transaction collects it: 2 per pixel, 4 per number of the other lists'
    /// items.
    #[must_use]
    pub fn memory(&self) -> usize {
        const PIXEL: usize = 2;
        const NUMBER: usize = 4;

        match self {
            Self::Palette { colors } => colors.len() * NUMBER,
            Self::Frame { pixels, .. }
            | Self::Patch { pixels, .. }
            | Self::Image { pixels, .. } => pixels.len() * PIXEL,
            Self::LightTable { entries, .. } => entries.len() * PIXEL,
            Self::ColumnBatch { columns, .. } => columns.len() * 7 * NUMBER,
            Self::SpanBatch { spans, .. } => spans.len() * 8 * NUMBER,
            Self::LineBatch { lines, .. } => lines.len() * 5 * NUMBER,
            _ => 0,
        }
    }

    /// A command that a `user_input` prompt sends as a request, whose response is that `user_input`'s text.
    #[must_use]
    pub const fn is_request(&self) -> bool {
        matches!(
            self,
            Self::Hello { .. } | Self::Size { .. } | Self::TextSize { .. } | Self::Commit { .. }
        )
    }
}
