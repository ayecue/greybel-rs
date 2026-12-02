#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    #[error("the line isn't valid termbase text: {0}")]
    Encoding(String),
    #[error("the line is written with terminal-extension 1.{0}; this terminal reads up to 1.{minor}", minor = crate::CommandLine::MINOR)]
    Minor(u64),
    #[error("there is no canvas {0}")]
    MissingCanvas(u32),
    #[error("there is no image {0}")]
    MissingImage(u32),
    #[error("the command has {actual} pixels; {target} are needed")]
    PixelCount { target: usize, actual: usize },
    #[error("color {color} isn't in the palette of {palette_len} colors")]
    Color { color: u16, palette_len: usize },
    #[error("a palette has at most 4096 colors, not {0}")]
    PaletteLimit(usize),
    #[error("{width} × {height} pixels is outside 1 to 4096 per side")]
    Size { width: u32, height: u32 },
    #[error("scale {0} is outside 1 to 4096 (1/256 to 16 UI pixels per canvas pixel)")]
    Scale(u32),
    #[error("canvas and image buffers would use more than {0} bytes")]
    MemoryLimit(usize),
}
