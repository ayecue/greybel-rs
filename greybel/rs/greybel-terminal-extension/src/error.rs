#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    #[error("the line isn't a header, numbers and strings separated by `|`")]
    Separator,
    #[error("the header {0:?} isn't the minor, the compression and a count")]
    Header(String),
    /// Compression 0 has the count of commands after the compression, compression 1 also the count of bytes.
    #[error(
        "a header with compression {compression} has {} numbers",
        if *compression == 0 { 3 } else { 4 }
    )]
    HeaderLength { compression: u64 },
    #[error("the header names {header} commands; the compressed batch has {batch}")]
    CommandCount { header: u64, batch: usize },
    #[error("a response line carries 1 response, not {0}")]
    ResponseCount(u64),
    #[error("a compressed batch has no numbers after its header")]
    CompressedValues,
    #[error("the line isn't valid termbase text: {0}")]
    Encoding(String),
    /// A number or string that isn't the command's value, such as `spans[12].u is 0.5, not an integer`.
    #[error("{message}")]
    Field {
        command: Option<&'static str>,
        message: String,
    },
    #[error("compression {0} isn't 0 (none) or 1 (DEFLATE)")]
    Compression(u64),
    #[error("the compressed batch isn't valid DEFLATE data")]
    Deflate,
    #[error("the compressed batch inflates to more than {0} bytes")]
    InflatedLimit(usize),
    #[error("the compressed batch isn't valid binary data: {0}")]
    Binary(String),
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
    #[error("there is no light table {0}")]
    MissingLightTable(u32),
    #[error("a light table has 1 to 256 levels, not {0}")]
    LightTableLevels(u32),
    #[error(
        "light table {table} has {actual} entries; {levels} levels of the palette's {palette_len} colors need {}",
        *levels as usize * palette_len
    )]
    LightTableSize {
        table: u32,
        levels: u32,
        palette_len: usize,
        actual: usize,
    },
}

impl CommandError {
    /// The name of the command a decoding failure belongs to.
    #[must_use]
    pub const fn command(&self) -> Option<&'static str> {
        match self {
            Self::Field { command, .. } => *command,
            _ => None,
        }
    }
}
