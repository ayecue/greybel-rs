use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Cursor;

use greybel_documents::{AsyncResourceProvider, FilePattern, PathResolution, Uri};
use greybel_terminal_extension::{CanvasLayer, Command, CommandLine, Compression};

use crate::assets::AssetFile;
use crate::output::BuildOutput;

/// One `build.pack` entry: PNG images and light tables as terminal-extension `Image` and `LightTable` commands in
/// upload files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    /// Glob patterns relative to the project folder.
    pub files: Vec<String>,
    /// Project-relative text file of `RRGGBB` or `RRGGBBAA` colors.
    pub palette: String,
    /// The first upload file's name in the asset folder.
    pub output: String,
    /// Project-relative GreyScript file listing the upload files and the images.
    pub module: String,
    pub first_image: u32,
    /// Glob patterns relative to the project folder: text files of palette index rows or PNG images as wide as the
    /// palette, one row per light level.
    pub light_tables: Vec<String>,
    pub first_light_table: u32,
    /// DEFLATE level, 0 to 9.
    pub level: u8,
}

/// The upload files and modules of a project's `build.pack` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSelection {
    pub entries: Vec<PackEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackBundle {
    /// Paths relative to the asset folder.
    pub parts: Vec<AssetFile>,
    pub modules: Vec<PackModule>,
}

/// A generated module of a `build.pack` entry, with what its upload files contain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackModule {
    pub source: Uri,
    /// Relative to the project folder.
    pub path: String,
    pub content: String,
    pub output: String,
    pub image_count: usize,
    pub light_table_count: usize,
    pub part_count: usize,
    /// Characters of the upload files, line breaks included.
    pub character_count: usize,
    /// The project's copy of the module is `content`.
    pub is_current: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PackError {
    #[error("The build.pack pattern `{0}` matches no file.")]
    UnmatchedPattern(String),
    #[error("The build.pack pattern `{0}` is not a valid glob.")]
    InvalidPattern(String),
    #[error("The build.pack file {0} can't be read: {1}")]
    Unreadable(String, String),
    #[error("{path} isn't a PNG image Greybel can read: {reason}")]
    Image { path: String, reason: String },
    #[error("{path} is {width} × {height} pixels; images are 1 to 4096 pixels per side.")]
    Size {
        path: String,
        width: u32,
        height: u32,
    },
    #[error("The palette {path} has {reason}.")]
    Palette { path: String, reason: String },
    #[error("{path}: pixel {x},{y} is #{color:08x}, which isn't in the palette {palette}.")]
    MissingColor {
        path: String,
        x: u32,
        y: u32,
        color: u32,
        palette: String,
    },
    #[error(
        "{path}: pixel {x},{y} is transparent, and the palette {palette} has no transparent color (alpha 00)."
    )]
    Transparent {
        path: String,
        x: u32,
        y: u32,
        palette: String,
    },
    #[error(
        "{path} alone needs a line of {characters} characters; an upload line has at most {} characters. Split the image.",
        PackSelection::LINE_LIMIT
    )]
    LineLimit { path: String, characters: usize },
    #[error(
        "{0} exists without the generated mark on its first line; build.pack replaces only the module it generated. Move the file or change `module`."
    )]
    UnmarkedModule(String),
    #[error("The build.pack upload file {0} is also an asset; rename `output`.")]
    Collision(String),
    #[error(
        "The build.pack entries \"{first}\" and \"{second}\" both use image id {id}; change `firstImage` so their ids don't overlap."
    )]
    ImageIdOverlap {
        first: String,
        second: String,
        id: u32,
    },
    #[error(
        "The build.pack entries \"{first}\" and \"{second}\" both use light table id {id}; change `firstLightTable` so their ids don't overlap."
    )]
    LightTableIdOverlap {
        first: String,
        second: String,
        id: u32,
    },
    #[error("The light table {path} {reason}.")]
    LightTable { path: String, reason: String },
}

/// An image or light table of an entry in sorted path order.
struct PackImage {
    path: String,
    command: Command,
}

impl PackImage {
    const fn id(&self) -> Option<u32> {
        match self.command {
            Command::Image { image, .. } => Some(image),
            Command::LightTable { table, .. } => Some(table),
            _ => None,
        }
    }
}

impl PackModule {
    /// What the upload files carry, such as `12 images and 2 light tables`.
    #[must_use]
    pub fn describe_contents(&self) -> String {
        if self.light_table_count == 0 {
            return format!("{} images", self.image_count);
        }

        format!(
            "{} images and {} light tables",
            self.image_count, self.light_table_count
        )
    }
}

/// The colors of a palette file by their palette index.
struct PackPalette {
    path: String,
    indexes: HashMap<u32, u16>,
    transparent: Option<u16>,
    /// The count of colors, duplicates included.
    length: usize,
}

impl PackSelection {
    /// Characters per upload line: the library's limit of command line characters per terminal update.
    pub const LINE_LIMIT: usize = 140_000;
    /// The first line of a generated module starts with this.
    pub const MARK: &str = "// Generated by greybel pack";

    /// Each pattern must match at least one file; `asset_paths` are the build's assets, relative to the asset
    /// folder, which no upload file may replace.
    pub async fn collect(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        asset_paths: &[String],
    ) -> Result<PackBundle, PackError> {
        let mut bundle = PackBundle::default();
        let mut image_ranges: Vec<(&str, u32, u32)> = Vec::new();
        let mut table_ranges: Vec<(&str, u32, u32)> = Vec::new();

        for entry in &self.entries {
            let palette = PackPalette::read(root, &entry.palette, provider).await?;
            let images = entry.read_images(root, provider, &palette).await?;
            let tables = entry.read_light_tables(root, provider, &palette).await?;

            if let Some(last) = images.last().and_then(PackImage::id) {
                if let Some(id) = Self::find_overlap(&image_ranges, entry.first_image, last) {
                    return Err(PackError::ImageIdOverlap {
                        first: id.0.to_owned(),
                        second: entry.output.clone(),
                        id: id.1,
                    });
                }

                image_ranges.push((&entry.output, entry.first_image, last));
            }

            if let Some(last) = tables.last().and_then(PackImage::id) {
                if let Some(id) = Self::find_overlap(&table_ranges, entry.first_light_table, last) {
                    return Err(PackError::LightTableIdOverlap {
                        first: id.0.to_owned(),
                        second: entry.output.clone(),
                        id: id.1,
                    });
                }

                table_ranges.push((&entry.output, entry.first_light_table, last));
            }

            let items: Vec<&PackImage> = images.iter().chain(&tables).collect();
            let lines = entry.write_lines(&items)?;
            let parts = PackEntry::split_parts(&lines);
            let names = entry.name_parts(parts.len());
            let mut module = entry
                .write_module(root, provider, &images, &tables, &names)
                .await?;

            module.character_count = parts.iter().map(|part| part.encode_utf16().count()).sum();

            for (name, content) in names.into_iter().zip(parts) {
                if asset_paths.contains(&name) || bundle.parts.iter().any(|part| part.path == name)
                {
                    return Err(PackError::Collision(name));
                }

                bundle.parts.push(AssetFile {
                    source: module.source.clone(),
                    path: name,
                    content,
                });
            }

            bundle.modules.push(module);
        }

        Ok(bundle)
    }

    /// The entry and first shared id of a range in `ranges` that `first..=last` overlaps.
    fn find_overlap<'a>(
        ranges: &[(&'a str, u32, u32)],
        first: u32,
        last: u32,
    ) -> Option<(&'a str, u32)> {
        ranges
            .iter()
            .find(|&&(_, other_first, other_last)| first <= other_last && other_first <= last)
            .map(|&(output, other_first, _)| (output, first.max(other_first)))
    }
}

impl PackEntry {
    /// The project-relative paths `patterns` match, sorted, each pattern matching at least one file.
    async fn find_sources(
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        patterns: &[String],
    ) -> Result<BTreeMap<String, Uri>, PackError> {
        let mut sources = BTreeMap::new();

        for pattern in patterns {
            if FilePattern::new(pattern, None).is_none() {
                return Err(PackError::InvalidPattern(pattern.clone()));
            }

            let matches = provider
                .find_files(root, pattern, None)
                .await
                .map_err(|error| PackError::Unreadable(pattern.clone(), error.to_string()))?;
            let mut has_match = false;

            for source in matches {
                if let Some(path) =
                    PathResolution::strip_folder(root, &source).filter(|path| !path.is_empty())
                {
                    has_match = true;
                    sources.insert(path.to_owned(), source);
                }
            }

            if !has_match {
                return Err(PackError::UnmatchedPattern(pattern.clone()));
            }
        }

        Ok(sources)
    }

    async fn read_bytes(
        provider: &impl AsyncResourceProvider,
        path: &str,
        source: &Uri,
    ) -> Result<Vec<u8>, PackError> {
        provider
            .read_bytes(source)
            .await
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?
            .ok_or_else(|| PackError::Unreadable(path.to_owned(), "the file is missing".to_owned()))
    }

    async fn read_images(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        palette: &PackPalette,
    ) -> Result<Vec<PackImage>, PackError> {
        let sources = Self::find_sources(root, provider, &self.files).await?;
        let mut images = Vec::with_capacity(sources.len());

        for (offset, (path, source)) in (0_u32..).zip(sources) {
            let bytes = Self::read_bytes(provider, &path, &source).await?;
            let (width, height, pixels) = palette.convert(&path, &bytes)?;

            images.push(PackImage {
                command: Command::Image {
                    image: self.first_image.saturating_add(offset),
                    width,
                    height,
                    pixels,
                },
                path,
            });
        }

        Ok(images)
    }

    async fn read_light_tables(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        palette: &PackPalette,
    ) -> Result<Vec<PackImage>, PackError> {
        let sources = Self::find_sources(root, provider, &self.light_tables).await?;
        let mut tables = Vec::with_capacity(sources.len());

        for (offset, (path, source)) in (0_u32..).zip(sources) {
            let bytes = Self::read_bytes(provider, &path, &source).await?;
            let (levels, entries) = if bytes.starts_with(PackPalette::PNG_SIGNATURE) {
                let (width, height, pixels) = palette.convert(&path, &bytes)?;

                if width as usize != palette.length {
                    return Err(PackError::LightTable {
                        path,
                        reason: format!(
                            "is {width} pixels wide; its rows need one pixel per color of the palette {} ({})",
                            palette.path, palette.length
                        ),
                    });
                }

                (height, pixels)
            } else {
                palette.read_rows(&path, &bytes)?
            };

            if levels == 0 || levels > CanvasLayer::LEVEL_LIMIT {
                return Err(PackError::LightTable {
                    path,
                    reason: format!(
                        "has {levels} rows; a light table has 1 to {} levels",
                        CanvasLayer::LEVEL_LIMIT
                    ),
                });
            }

            tables.push(PackImage {
                command: Command::LightTable {
                    table: self.first_light_table.saturating_add(offset),
                    levels,
                    entries,
                },
                path,
            });
        }

        Ok(tables)
    }

    /// Command lines of at most `LINE_LIMIT` characters, as many images and light tables in each as fit.
    fn write_lines(&self, images: &[&PackImage]) -> Result<Vec<String>, PackError> {
        let commands: Vec<Command> = images.iter().map(|image| image.command.clone()).collect();
        let line = CommandLine::new().with_compression(Compression::Deflate {
            level: self.level.min(9),
        });
        let fit = |start: usize, end: usize| {
            let text = line.write(&commands[start..end]);

            (text.encode_utf16().count() <= PackSelection::LINE_LIMIT).then_some(text)
        };
        let mut lines = Vec::new();
        let mut start = 0;

        while start < commands.len() {
            let Some(mut text) = fit(start, start + 1) else {
                return Err(PackError::LineLimit {
                    path: images[start].path.clone(),
                    characters: line.write(&commands[start..=start]).encode_utf16().count(),
                });
            };
            let mut fit_end = start + 1;
            let mut overflow_end = commands.len() + 1;
            let mut step = 1;

            while fit_end + step <= commands.len() {
                match fit(start, fit_end + step) {
                    Some(longer) => {
                        fit_end += step;
                        text = longer;
                        step *= 2;
                    }
                    None => {
                        overflow_end = fit_end + step;
                        break;
                    }
                }
            }

            overflow_end = overflow_end.min(commands.len() + 1);

            while overflow_end - fit_end > 1 {
                let middle = fit_end + (overflow_end - fit_end) / 2;

                match fit(start, middle) {
                    Some(longer) => {
                        fit_end = middle;
                        text = longer;
                    }
                    None => overflow_end = middle,
                }
            }

            lines.push(text);
            start = fit_end;
        }

        Ok(lines)
    }

    /// Upload files of at most `GAME_FILE_LIMIT` characters, cut between lines.
    fn split_parts(lines: &[String]) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        let mut length = 0;

        for line in lines {
            let line_length = line.encode_utf16().count();

            match parts.last_mut() {
                Some(part) if length + 1 + line_length <= BuildOutput::GAME_FILE_LIMIT => {
                    part.push('\n');
                    part.push_str(line);
                    length += 1 + line_length;
                }
                _ => {
                    parts.push(line.clone());
                    length = line_length;
                }
            }
        }

        if parts.is_empty() {
            parts.push(String::new());
        }

        parts
    }

    /// `walls.pak`, `walls.2.pak`, …
    fn name_parts(&self, count: usize) -> Vec<String> {
        let (stem, extension) = match self.output.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
            _ => (self.output.as_str(), String::new()),
        };

        (1..=count)
            .map(|number| {
                if number == 1 {
                    self.output.clone()
                } else {
                    format!("{stem}.{number}{extension}")
                }
            })
            .collect()
    }

    async fn write_module(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        images: &[PackImage],
        tables: &[PackImage],
        names: &[String],
    ) -> Result<PackModule, PackError> {
        let source = root
            .join_path(&[self.module.as_str()])
            .map_err(|error| PackError::Unreadable(self.module.clone(), error.to_string()))?;
        let current = provider
            .read(&source)
            .await
            .map_err(|error| PackError::Unreadable(self.module.clone(), error.to_string()))?;

        if current
            .as_deref()
            .is_some_and(|text| !text.starts_with(PackSelection::MARK))
        {
            return Err(PackError::UnmarkedModule(self.module.clone()));
        }

        let mut content = format!(
            "{} from build.pack \"{}\"; edit greybel.json instead.\n#import gfx from \"greybel:canvas\"\n\nexport const FILES = [\n",
            PackSelection::MARK,
            self.output
        );

        for name in names {
            let _ = writeln!(content, "\t#envar ASSET_FOLDER + \"{name}\",");
        }

        content.push_str("]\nexport const IMAGES = {\n");

        for image in images {
            if let Command::Image {
                image: id,
                width,
                height,
                ..
            } = image.command
            {
                let _ = writeln!(
                    content,
                    "\t\"{}\": gfx.Image.reserve({id}, {width}, {height}),",
                    image.path
                );
            }
        }

        content.push_str("}\n");

        if !self.light_tables.is_empty() {
            content.push_str("export const LIGHT_TABLES = {\n");

            for table in tables {
                if let Command::LightTable {
                    table: id, levels, ..
                } = table.command
                {
                    let _ = writeln!(
                        content,
                        "\t\"{}\": gfx.LightTable.reserve({id}, {levels}),",
                        table.path
                    );
                }
            }

            content.push_str("}\n");
        }

        let is_current = current.as_deref() == Some(content.as_str());

        Ok(PackModule {
            source,
            path: self.module.clone(),
            content,
            output: self.output.clone(),
            image_count: images.len(),
            light_table_count: tables.len(),
            part_count: names.len(),
            character_count: 0,
            is_current,
        })
    }
}

impl PackPalette {
    const PNG_SIGNATURE: &[u8] = b"\x89PNG";

    async fn read(
        root: &Uri,
        path: &str,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Self, PackError> {
        let source = root
            .join_path(&[path])
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?;
        let text = provider
            .read(&source)
            .await
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?
            .ok_or_else(|| {
                PackError::Unreadable(path.to_owned(), "the file is missing".to_owned())
            })?;

        Self::parse(path, &text)
    }

    fn parse(path: &str, text: &str) -> Result<Self, PackError> {
        let mut palette = Self {
            path: path.to_owned(),
            indexes: HashMap::new(),
            transparent: None,
            length: 0,
        };
        let create_error = |reason: String| PackError::Palette {
            path: path.to_owned(),
            reason,
        };

        for (index, word) in text.split_whitespace().enumerate() {
            let color = match word.len() {
                6 => u32::from_str_radix(word, 16).map(|color| (color << 8) | 0xff),
                8 => u32::from_str_radix(word, 16),
                _ => {
                    return Err(create_error(format!(
                        "`{word}`, which isn't RRGGBB or RRGGBBAA"
                    )));
                }
            }
            .map_err(|_| create_error(format!("`{word}`, which isn't hexadecimal")))?;

            if index >= CanvasLayer::PALETTE_LIMIT {
                return Err(create_error(format!(
                    "more than {} colors",
                    CanvasLayer::PALETTE_LIMIT
                )));
            }

            let index = u16::try_from(index).unwrap_or(u16::MAX);

            palette.indexes.entry(color).or_insert(index);

            if Self::is_transparent(color) && palette.transparent.is_none() {
                palette.transparent = Some(index);
            }

            palette.length += 1;
        }

        if palette.indexes.is_empty() {
            return Err(create_error("no colors".to_owned()));
        }

        Ok(palette)
    }

    /// The image's size and its pixels as palette indices, row by row.
    fn convert(&self, path: &str, bytes: &[u8]) -> Result<(u32, u32, Vec<u16>), PackError> {
        let create_error = |error: png::DecodingError| PackError::Image {
            path: path.to_owned(),
            reason: error.to_string(),
        };
        let mut decoder = png::Decoder::new(Cursor::new(bytes));

        decoder.set_transformations(png::Transformations::normalize_to_color8());

        let mut reader = decoder.read_info().map_err(create_error)?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or_else(|| PackError::Image {
                    path: path.to_owned(),
                    reason: "the image is too large".to_owned(),
                })?
        ];
        let info = reader.next_frame(&mut buffer).map_err(create_error)?;
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => {
                return Err(PackError::Image {
                    path: path.to_owned(),
                    reason: "its palette didn't expand".to_owned(),
                });
            }
        };

        if info.width == 0
            || info.height == 0
            || info.width > CanvasLayer::SIZE_LIMIT
            || info.height > CanvasLayer::SIZE_LIMIT
        {
            return Err(PackError::Size {
                path: path.to_owned(),
                width: info.width,
                height: info.height,
            });
        }

        let mut pixels = Vec::with_capacity(info.width as usize * info.height as usize);

        for y in 0..info.height {
            let row = &buffer[y as usize * info.line_size..];

            for x in 0..info.width {
                let pixel = &row[x as usize * channels..(x as usize + 1) * channels];
                let [r, g, b, a] = match *pixel {
                    [gray] => [gray, gray, gray, u8::MAX],
                    [gray, alpha] => [gray, gray, gray, alpha],
                    [r, g, b] => [r, g, b, u8::MAX],
                    [r, g, b, a] => [r, g, b, a],
                    _ => unreachable!("1 to 4 channels"),
                };

                pixels.push(self.find(path, x, y, u32::from_be_bytes([r, g, b, a]))?);
            }
        }

        Ok((info.width, info.height, pixels))
    }

    /// The levels and entries of a light table text: one line of palette indices per level, empty lines skipped.
    fn read_rows(&self, path: &str, bytes: &[u8]) -> Result<(u32, Vec<u16>), PackError> {
        let create_error = |reason: String| PackError::LightTable {
            path: path.to_owned(),
            reason,
        };
        let text = std::str::from_utf8(bytes)
            .map_err(|_| create_error("isn't UTF-8 text or a PNG image".to_owned()))?;
        let mut levels = 0_u32;
        let mut entries = Vec::new();

        for (number, line) in (1..).zip(text.lines()) {
            let words: Vec<&str> = line.split_whitespace().collect();

            if words.is_empty() {
                continue;
            }

            if words.len() != self.length {
                return Err(create_error(format!(
                    "has {} indices on line {number}; each row needs one per color of the palette {} ({})",
                    words.len(),
                    self.path,
                    self.length
                )));
            }

            for word in words {
                let index = word
                    .parse::<u16>()
                    .ok()
                    .filter(|&index| usize::from(index) < self.length)
                    .ok_or_else(|| {
                        create_error(format!(
                            "has `{word}` on line {number}, which isn't an index of the palette {} (0 to {})",
                            self.path,
                            self.length - 1
                        ))
                    })?;

                entries.push(index);
            }

            levels += 1;
        }

        Ok((levels, entries))
    }

    /// `color` is `0xRRGGBBAA`.
    const fn is_transparent(color: u32) -> bool {
        color.to_be_bytes()[3] == 0
    }

    fn find(&self, path: &str, x: u32, y: u32, color: u32) -> Result<u16, PackError> {
        if Self::is_transparent(color) {
            return self.transparent.ok_or_else(|| PackError::Transparent {
                path: path.to_owned(),
                x,
                y,
                palette: self.path.clone(),
            });
        }

        self.indexes
            .get(&color)
            .copied()
            .ok_or_else(|| PackError::MissingColor {
                path: path.to_owned(),
                x,
                y,
                color,
                palette: self.path.clone(),
            })
    }
}

/// A provider that reads the generated modules of a pack bundle instead of the project's copies, so a build or run
/// never uses stale image ids.
pub struct PackOverlay<P> {
    inner: P,
    modules: HashMap<Uri, String>,
}

impl<P: AsyncResourceProvider> PackOverlay<P> {
    #[must_use]
    pub fn new(inner: P, bundle: &PackBundle) -> Self {
        let mut overlay = Self {
            inner,
            modules: HashMap::new(),
        };

        overlay.extend(bundle);

        overlay
    }

    /// The build reads `content` for `source` instead of the project's copy.
    pub fn insert(&mut self, source: Uri, content: String) {
        self.modules.insert(source, content);
    }

    pub fn extend(&mut self, bundle: &PackBundle) {
        self.modules.extend(
            bundle
                .modules
                .iter()
                .map(|module| (module.source.clone(), module.content.clone())),
        );
    }
}

impl<P: AsyncResourceProvider> AsyncResourceProvider for PackOverlay<P> {
    async fn resolve(&self, target: &str) -> std::io::Result<Uri> {
        self.inner.resolve(target).await
    }

    async fn resolve_relative(&self, source: &Uri, target: &str) -> std::io::Result<Uri> {
        self.inner.resolve_relative(source, target).await
    }

    async fn read(&self, uri: &Uri) -> std::io::Result<Option<String>> {
        match self.modules.get(uri) {
            Some(content) => Ok(Some(content.clone())),
            None => self.inner.read(uri).await,
        }
    }

    async fn find_files(
        &self,
        folder: &Uri,
        include: &str,
        exclude: Option<&str>,
    ) -> std::io::Result<Vec<Uri>> {
        self.inner.find_files(folder, include, exclude).await
    }

    async fn read_bytes(&self, uri: &Uri) -> std::io::Result<Option<Vec<u8>>> {
        self.inner.read_bytes(uri).await
    }
}
