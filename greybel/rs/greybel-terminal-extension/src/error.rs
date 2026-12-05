use crate::SceneKind;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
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
    #[error("there is no scene")]
    MissingScene,
    #[error("the terminal has a scene")]
    SceneExists,
    #[error("{command} needs a {} scene; the scene is {}", SceneKind::describe_list(kinds), SceneKind::describe(*scene))]
    SceneKind {
        command: &'static str,
        kinds: &'static [SceneKind],
        scene: SceneKind,
    },
    #[error("pitch {0} is outside -85 to 85 degrees")]
    Pitch(f64),
    #[error("a mesh has 3 to 65536 vertices, not {0}")]
    VertexCount(usize),
    #[error("a mesh has at least one triangle")]
    TriangleCount,
    #[error("triangle {triangle} of the mesh names vertex {vertex} of {count}")]
    VertexIndex {
        triangle: usize,
        vertex: u32,
        count: usize,
    },
    #[error("field of view {0} is outside 30 to 120 degrees")]
    FieldOfView(f64),
    #[error("angle {0} isn't a finite number of degrees")]
    Angle(f64),
    #[error("a wall's bottom {bottom} is above its top {top}")]
    WallHeight { bottom: f64, top: f64 },
    #[error("turn width {0} is outside 1 to 16777216 texels")]
    TurnWidth(u32),
    #[error("there is no image {0}")]
    MissingImage(u32),
    #[error("there is no object {0}")]
    MissingObject(u32),
    #[error("object {object} isn't a {kind}")]
    ObjectKind { object: u32, kind: &'static str },
    #[error("image {image} is used by object {object}")]
    ImageUse { image: u32, object: u32 },
    #[error(
        "image {image} is used by object {object}; its replacement must be {width} × {height} pixels"
    )]
    ImageReplacement {
        image: u32,
        object: u32,
        width: u32,
        height: u32,
    },
    #[error("the command has {actual} pixels; {target} are needed")]
    PixelCount { target: usize, actual: usize },
    #[error("the command has {actual} tiles; {target} are needed")]
    TileCount { target: usize, actual: usize },
    #[error("color {color} isn't in the palette of {palette_len} colors")]
    Color { color: u16, palette_len: usize },
    #[error("a palette has at most 4096 colors, not {0}")]
    PaletteLimit(usize),
    #[error("{width} × {height} pixels is outside 1 to 1024 per side")]
    Size { width: u32, height: u32 },
    #[error("scale {0} is outside 0.00390625 to 16 UI pixels per scene pixel")]
    Scale(f64),
    #[error("scale {0} is outside 0.00390625 to 64 (a negative scale mirrors)")]
    ObjectScale(f64),
    #[error("{0} is outside -65536 to 65536 pixels or world units")]
    Position(f64),
    #[error("{0} is outside 0 to 65536 pixels or world units")]
    Extent(f64),
    #[error(
        "source area {x}, {y}, {width} × {height} isn't inside image {image} of {image_width} × {image_height} pixels"
    )]
    SourceArea {
        image: u32,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        image_width: u32,
        image_height: u32,
    },
    #[error("a tile map has 1 to 256 columns and rows and tiles of 1 to 1024 pixels per side")]
    TileSize,
    #[error(
        "tile area {x}, {y}, {width} × {height} isn't inside the {columns} × {rows} tiles of object {object}"
    )]
    TileArea {
        object: u32,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        columns: u32,
        rows: u32,
    },
    #[error("a polygon has 3 to 64 points, not {0}")]
    PointCount(usize),
    #[error("the polygon isn't convex")]
    Convexity,
    #[error("a text has at most 256 UTF-16 units, not {0}")]
    TextLength(usize),
    #[error("text size {0} is outside 4 to 128 pixels")]
    TextSize(u32),
    #[error("a terminal has at most 4096 objects")]
    ObjectLimit,
    #[error("the scene would use more than 20000 triangles")]
    TriangleLimit,
    #[error("images and the scene would use more than {0} bytes")]
    MemoryLimit(usize),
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
