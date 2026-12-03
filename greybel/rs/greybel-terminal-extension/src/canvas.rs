use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::{Area, Column, Command, CommandError, DockSide, Line, Rgba, Span, TerminalSize};

/// Drawing writes palette indices to each canvas's back buffer; `show` resolves them through the current palette into
/// the front buffer, so a palette change recolors what is drawn at the next `show`.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasLayer {
    palette: ShadedPalette,
    entries: BTreeMap<u32, CanvasEntry>,
    images: BTreeMap<u32, SourceImage>,
    light_tables: BTreeMap<u32, LightTable>,
    dock: DockSide,
}

#[derive(Debug, Clone, PartialEq)]
struct CanvasEntry {
    area: Area,
    scale: f32,
    /// A palette index per pixel, `NO_INDEX` where the pixel is transparent or `overlay` has its color.
    indices: Vec<u16>,
    /// The multiply shade of each pixel's index; 255 for unshaded pixels and those a light table shaded.
    shades: Vec<u8>,
    /// By pixel, the colors of pixels where a translucent color was blended over the back buffer.
    overlay: BTreeMap<usize, Rgba>,
    /// The light table id of `Shading`, 0 for the multiply.
    light_table: u32,
    front: Option<Arc<[Rgba]>>,
    version: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct SourceImage {
    width: u32,
    height: u32,
    /// Palette indices, row by row.
    pixels: Vec<u16>,
}

/// The palette's colors multiplied by each shade, as [`Rgba::darken`] does, built per shade on its first use, so
/// showing a pixel is a table read. At most 255 × 4096 colors.
#[derive(Debug, Clone)]
struct ShadedPalette {
    colors: Vec<Rgba>,
    /// By shade 0 to 254; shade 255 is `colors`.
    rows: Box<[OnceLock<Box<[Rgba]>>]>,
}

#[derive(Debug, Clone, PartialEq)]
struct LightTable {
    levels: u32,
    entries: Vec<u16>,
}

/// How a drawing command turns an image pixel's index and the entry's shade into a back-buffer index and shade.
#[derive(Clone, Copy)]
enum Shader<'a> {
    Multiply,
    /// `entries` has `levels` rows as long as the palette.
    Table {
        entries: &'a [u16],
        levels: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanvasScene {
    pub placements: Vec<CanvasPlacement>,
    pub dock: DockSide,
}

/// In UI pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasRegion {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text_y: f32,
    pub text_height: f32,
}

/// A visible canvas: `area` is its position in UI pixels from the region's top left and its size in canvas pixels,
/// each drawn as `scale` × `scale` UI pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasPlacement {
    pub id: u32,
    pub version: u64,
    pub area: Area,
    pub scale: f32,
    pub pixels: Arc<[Rgba]>,
}

impl Default for CanvasLayer {
    fn default() -> Self {
        Self {
            palette: ShadedPalette::new(Vec::new()),
            entries: BTreeMap::new(),
            images: BTreeMap::new(),
            light_tables: BTreeMap::new(),
            dock: DockSide::Top,
        }
    }
}

impl Default for CanvasScene {
    fn default() -> Self {
        Self {
            placements: Vec::new(),
            dock: DockSide::Top,
        }
    }
}

impl CanvasLayer {
    pub const LEVEL_LIMIT: u32 = 256;
    pub const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
    pub const PALETTE_LIMIT: usize = 4096;
    pub const SCALE_LIMIT: u32 = 16 * Command::SCALE_UNIT;
    pub const SIZE_LIMIT: u32 = 4096;

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn apply(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Dock { side } => {
                self.dock = *side;

                Ok(())
            }
            Command::Palette { colors } => self.set_palette(colors),
            Command::Canvas {
                canvas,
                area,
                scale,
            } => self.create_canvas(*canvas, *area, *scale),
            Command::Frame { canvas, pixels } => self.replace_pixels(*canvas, pixels),
            Command::Patch {
                canvas,
                area,
                pixels,
            } => self.patch(*canvas, *area, pixels),
            Command::Fill {
                canvas,
                area,
                color,
            } => self.fill(*canvas, *area, *color),
            Command::Image {
                image,
                width,
                height,
                pixels,
            } => self.upload_image(*image, *width, *height, pixels),
            Command::Blit {
                canvas,
                image,
                target,
                source,
                shade,
            } => self.blit(*canvas, *image, *target, *source, *shade),
            Command::ColumnBatch {
                canvas,
                image,
                columns,
            } => self.draw_columns(*canvas, *image, columns),
            Command::SpanBatch {
                canvas,
                image,
                spans,
            } => self.draw_spans(*canvas, *image, spans),
            Command::LineBatch { canvas, lines } => self.draw_lines(*canvas, lines),
            Command::LightTable {
                table,
                levels,
                entries,
            } => self.upload_light_table(*table, *levels, entries),
            Command::Shading { canvas, table } => {
                self.find_canvas(*canvas)?.light_table = *table;

                Ok(())
            }
            Command::Show { canvas } => self.show(*canvas),
            Command::Destroy { canvas } => self
                .entries
                .remove(canvas)
                .map(|_| ())
                .ok_or(CommandError::MissingCanvas(*canvas)),
            _ => Ok(()),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    #[must_use]
    pub const fn dock(&self) -> DockSide {
        self.dock
    }

    #[must_use]
    pub fn memory(&self) -> usize {
        self.entries
            .values()
            .map(CanvasEntry::memory)
            .sum::<usize>()
            + self.images.values().map(SourceImage::memory).sum::<usize>()
            + self
                .light_tables
                .values()
                .map(LightTable::memory)
                .sum::<usize>()
    }

    #[must_use]
    pub fn scene(&self) -> CanvasScene {
        CanvasScene {
            dock: self.dock,
            placements: self
                .entries
                .iter()
                .filter_map(|(&id, canvas)| {
                    canvas.front.as_ref().map(|pixels| CanvasPlacement {
                        id,
                        version: canvas.version,
                        area: canvas.area,
                        scale: canvas.scale,
                        pixels: Arc::clone(pixels),
                    })
                })
                .collect(),
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn text_size(&self, window: TerminalSize) -> TerminalSize {
        self.scene()
            .region_for(window.width as f32, window.height as f32)
            .text_size()
    }

    fn set_palette(&mut self, colors: &[u32]) -> Result<(), CommandError> {
        if colors.len() > Self::PALETTE_LIMIT {
            return Err(CommandError::PaletteLimit(colors.len()));
        }

        self.palette = ShadedPalette::new(colors.iter().copied().map(Rgba::from_rgba).collect());

        Ok(())
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a scale is at most 4096, exact in f32"
    )]
    fn create_canvas(&mut self, id: u32, area: Area, scale: u32) -> Result<(), CommandError> {
        Self::check_size(area.width, area.height)?;

        if scale == 0 || scale > Self::SCALE_LIMIT {
            return Err(CommandError::Scale(scale));
        }

        let scale = scale as f32 / Command::SCALE_UNIT as f32;

        let count = Self::pixel_count(area.width, area.height);
        let previous = self.entries.get(&id).map_or(0, CanvasEntry::memory);
        let version = self
            .entries
            .get(&id)
            .map_or(0, |canvas| canvas.version)
            .wrapping_add(1);

        self.check_memory(count * CanvasEntry::PIXEL_MEMORY, previous)?;
        self.entries.insert(
            id,
            CanvasEntry {
                area,
                scale,
                indices: vec![CanvasEntry::NO_INDEX; count],
                shades: vec![u8::MAX; count],
                overlay: BTreeMap::new(),
                light_table: 0,
                front: None,
                version,
            },
        );

        Ok(())
    }

    fn replace_pixels(&mut self, id: u32, pixels: &[u16]) -> Result<(), CommandError> {
        let canvas = self
            .entries
            .get_mut(&id)
            .ok_or(CommandError::MissingCanvas(id))?;

        Self::check_pixels(self.palette.colors(), pixels, canvas.indices.len())?;
        canvas.indices.copy_from_slice(pixels);
        canvas.shades.fill(u8::MAX);
        canvas.overlay.clear();

        Ok(())
    }

    fn patch(&mut self, id: u32, area: Area, pixels: &[u16]) -> Result<(), CommandError> {
        Self::check_pixels(
            self.palette.colors(),
            pixels,
            Self::pixel_count(area.width, area.height),
        )?;

        let canvas = self.find_canvas(id)?;

        for (index, &color) in pixels.iter().enumerate() {
            let x = area.x + Self::to_offset(index % area.width as usize);
            let y = area.y + Self::to_offset(index / area.width as usize);

            canvas.write(x, y, color);
        }

        Ok(())
    }

    fn fill(&mut self, id: u32, area: Area, color: u16) -> Result<(), CommandError> {
        Self::find_color(self.palette.colors(), color)?;

        let canvas = self.find_canvas(id)?;

        for y in area.y..area.y.saturating_add(Self::to_offset(area.height as usize)) {
            for x in area.x..area.x.saturating_add(Self::to_offset(area.width as usize)) {
                canvas.write(x, y, color);
            }
        }

        Ok(())
    }

    fn upload_image(
        &mut self,
        id: u32,
        width: u32,
        height: u32,
        pixels: &[u16],
    ) -> Result<(), CommandError> {
        Self::check_size(width, height)?;

        let count = Self::pixel_count(width, height);
        let previous = self.images.get(&id).map_or(0, SourceImage::memory);

        self.check_memory(count * size_of::<u16>(), previous)?;
        Self::check_pixels(self.palette.colors(), pixels, count)?;
        self.images.insert(
            id,
            SourceImage {
                width,
                height,
                pixels: pixels.to_vec(),
            },
        );

        Ok(())
    }

    fn upload_light_table(
        &mut self,
        id: u32,
        levels: u32,
        entries: &[u16],
    ) -> Result<(), CommandError> {
        if levels == 0 || levels > Self::LEVEL_LIMIT {
            return Err(CommandError::LightTableLevels(levels));
        }

        let previous = self.light_tables.get(&id).map_or(0, LightTable::memory);

        self.check_memory(size_of_val(entries), previous)?;
        self.light_tables.insert(
            id,
            LightTable {
                levels,
                entries: entries.to_vec(),
            },
        );

        Ok(())
    }

    /// The shading of a canvas whose `Shading` named `table`; a light table must have a row per level for every
    /// palette color.
    fn find_shader<'a>(
        light_tables: &'a BTreeMap<u32, LightTable>,
        palette: &[Rgba],
        table: u32,
    ) -> Result<Shader<'a>, CommandError> {
        if table == 0 {
            return Ok(Shader::Multiply);
        }

        let light_table = light_tables
            .get(&table)
            .ok_or(CommandError::MissingLightTable(table))?;
        let target = light_table.levels as usize * palette.len();

        if light_table.entries.len() != target {
            return Err(CommandError::LightTableSize {
                table,
                levels: light_table.levels,
                palette_len: palette.len(),
                actual: light_table.entries.len(),
            });
        }

        Ok(Shader::Table {
            entries: &light_table.entries,
            levels: light_table.levels,
        })
    }

    fn blit(
        &mut self,
        canvas_id: u32,
        image_id: u32,
        target: Area,
        source: Area,
        shade: u8,
    ) -> Result<(), CommandError> {
        let image = self
            .images
            .get(&image_id)
            .ok_or(CommandError::MissingImage(image_id))?;
        let canvas = self
            .entries
            .get_mut(&canvas_id)
            .ok_or(CommandError::MissingCanvas(canvas_id))?;
        let shader = Self::find_shader(
            &self.light_tables,
            self.palette.colors(),
            canvas.light_table,
        )?;
        let palette = &self.palette;

        if target.width == 0 || target.height == 0 {
            return Ok(());
        }

        let row_shader = shader.select(shade, palette.colors().len());

        for row in 0..target.height {
            let source_y = source.y + Self::scale_offset(row, source.height, target.height);

            for column in 0..target.width {
                let source_x = source.x + Self::scale_offset(column, source.width, target.width);

                if let Some(index) = image.read(source_x, source_y) {
                    canvas.draw(
                        target.x + Self::to_offset(column as usize),
                        target.y + Self::to_offset(row as usize),
                        index,
                        row_shader,
                        palette,
                    );
                }
            }
        }

        Ok(())
    }

    fn draw_columns(
        &mut self,
        canvas_id: u32,
        image_id: u32,
        columns: &[Column],
    ) -> Result<(), CommandError> {
        let image = self
            .images
            .get(&image_id)
            .ok_or(CommandError::MissingImage(image_id))?;
        let canvas = self
            .entries
            .get_mut(&canvas_id)
            .ok_or(CommandError::MissingCanvas(canvas_id))?;
        let shader = Self::find_shader(
            &self.light_tables,
            self.palette.colors(),
            canvas.light_table,
        )?;
        let palette = &self.palette;
        let source_x = |column: &Column| i32::try_from(column.source_x).unwrap_or(i32::MAX);
        let image_height = i64::from(image.height);

        for column in columns {
            let (top, bottom) = canvas.visible_rows(column.top, column.height);
            let row_shader = shader.select(column.shade, palette.colors().len());

            for y in top..bottom {
                let position = i64::from(column.v)
                    + i64::from(column.dv) * (i64::from(y) - i64::from(column.top));
                let source_y =
                    i32::try_from((position >> 16).rem_euclid(image_height)).unwrap_or(0);

                if let Some(index) = image.read(source_x(column), source_y) {
                    canvas.draw(column.x, y, index, row_shader, palette);
                }
            }
        }

        Ok(())
    }

    fn draw_spans(
        &mut self,
        canvas_id: u32,
        image_id: u32,
        spans: &[Span],
    ) -> Result<(), CommandError> {
        let image = self
            .images
            .get(&image_id)
            .ok_or(CommandError::MissingImage(image_id))?;
        let canvas = self
            .entries
            .get_mut(&canvas_id)
            .ok_or(CommandError::MissingCanvas(canvas_id))?;
        let shader = Self::find_shader(
            &self.light_tables,
            self.palette.colors(),
            canvas.light_table,
        )?;
        let palette = &self.palette;
        let right = i32::try_from(canvas.area.width).unwrap_or(i32::MAX);

        for span in spans {
            if span.y < 0 || span.y >= i32::try_from(canvas.area.height).unwrap_or(i32::MAX) {
                continue;
            }

            let row_shader = shader.select(span.shade, palette.colors().len());

            let first = span.x1.max(0);
            let end = span.x2.min(right);

            for x in first..end {
                let offset = f64::from(x) - f64::from(span.x1);
                let u = (f64::from(span.u) + f64::from(span.du) * offset) / Command::TEXTURE_UNIT;
                let v = (f64::from(span.v) + f64::from(span.dv) * offset) / Command::TEXTURE_UNIT;

                if let Some(index) = image.read_modulo(u, v) {
                    canvas.draw(x, span.y, index, row_shader, palette);
                }
            }
        }

        Ok(())
    }

    fn draw_lines(&mut self, canvas_id: u32, lines: &[Line]) -> Result<(), CommandError> {
        for line in lines {
            Self::find_color(self.palette.colors(), line.color)?;
        }

        let canvas = self.find_canvas(canvas_id)?;

        for line in lines {
            canvas.draw_line(*line, line.color);
        }

        Ok(())
    }

    fn show(&mut self, id: u32) -> Result<(), CommandError> {
        let canvas = self
            .entries
            .get_mut(&id)
            .ok_or(CommandError::MissingCanvas(id))?;
        let mut front = canvas.front.take();

        // A front buffer that no scene shares any more is rewritten in place.
        match front.as_mut().and_then(Arc::get_mut) {
            Some(pixels) => canvas.resolve_front(pixels, &self.palette),
            None => {
                let mut pixels = vec![Rgba::TRANSPARENT; canvas.indices.len()];

                canvas.resolve_front(&mut pixels, &self.palette);
                front = Some(Arc::from(pixels));
            }
        }

        canvas.front = front;
        canvas.version = canvas.version.wrapping_add(1);

        Ok(())
    }

    fn find_canvas(&mut self, id: u32) -> Result<&mut CanvasEntry, CommandError> {
        self.entries
            .get_mut(&id)
            .ok_or(CommandError::MissingCanvas(id))
    }

    fn check_size(width: u32, height: u32) -> Result<(), CommandError> {
        if width == 0 || height == 0 || width > Self::SIZE_LIMIT || height > Self::SIZE_LIMIT {
            return Err(CommandError::Size { width, height });
        }

        Ok(())
    }

    fn check_memory(&self, addition: usize, replacement: usize) -> Result<(), CommandError> {
        if self.memory() - replacement + addition > Self::MEMORY_LIMIT {
            return Err(CommandError::MemoryLimit(Self::MEMORY_LIMIT));
        }

        Ok(())
    }

    fn check_pixels(palette: &[Rgba], pixels: &[u16], count: usize) -> Result<(), CommandError> {
        if pixels.len() != count {
            return Err(CommandError::PixelCount {
                target: count,
                actual: pixels.len(),
            });
        }

        for &index in pixels {
            Self::find_color(palette, index)?;
        }

        Ok(())
    }

    fn find_color(palette: &[Rgba], index: u16) -> Result<Rgba, CommandError> {
        palette
            .get(usize::from(index))
            .copied()
            .ok_or(CommandError::Color {
                color: index,
                palette_len: palette.len(),
            })
    }

    fn pixel_count(width: u32, height: u32) -> usize {
        width as usize * height as usize
    }

    fn to_offset(value: usize) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }

    fn scale_offset(offset: u32, source: u32, target: u32) -> i32 {
        let source_offset = u64::from(offset) * u64::from(source) / u64::from(target.max(1));

        i32::try_from(source_offset).unwrap_or(i32::MAX)
    }
}

impl ShadedPalette {
    fn new(colors: Vec<Rgba>) -> Self {
        Self {
            colors,
            rows: (0..u8::MAX).map(|_| OnceLock::new()).collect(),
        }
    }

    fn colors(&self) -> &[Rgba] {
        &self.colors
    }

    fn row(&self, shade: u8) -> &[Rgba] {
        if shade == u8::MAX {
            return &self.colors;
        }

        self.rows[usize::from(shade)].get_or_init(|| {
            self.colors
                .iter()
                .map(|color| color.darken(shade))
                .collect()
        })
    }
}

/// The cached rows follow from the colors.
impl PartialEq for ShadedPalette {
    fn eq(&self, other: &Self) -> bool {
        self.colors == other.colors
    }
}

impl CanvasEntry {
    const NO_INDEX: u16 = u16::MAX;
    /// Bytes per overlay pixel: its position and color.
    const OVERLAY_MEMORY: usize = size_of::<u32>() + size_of::<Rgba>();
    /// Bytes per pixel: its index and shade in the back buffer and its color in the front buffer.
    const PIXEL_MEMORY: usize = size_of::<u16>() + size_of::<u8>() + size_of::<Rgba>();

    fn memory(&self) -> usize {
        self.indices.len() * Self::PIXEL_MEMORY + self.overlay.len() * Self::OVERLAY_MEMORY
    }

    /// Writes the colors the pixels show with `palette` to `pixels`.
    fn resolve_front(&self, pixels: &mut [Rgba], palette: &ShadedPalette) {
        let mut row_shade = u8::MAX;
        let mut row = palette.colors();

        for ((pixel, &index), &shade) in pixels.iter_mut().zip(&self.indices).zip(&self.shades) {
            if shade != row_shade {
                row = palette.row(shade);
                row_shade = shade;
            }

            *pixel = row
                .get(usize::from(index))
                .copied()
                .unwrap_or(Rgba::TRANSPARENT);
        }

        for (&pixel, &color) in &self.overlay {
            pixels[pixel] = color;
        }
    }

    /// The color pixel `pixel` shows with `palette`.
    fn resolve(&self, pixel: usize, palette: &ShadedPalette) -> Rgba {
        if !self.overlay.is_empty()
            && let Some(color) = self.overlay.get(&pixel)
        {
            return *color;
        }

        palette
            .row(self.shades[pixel])
            .get(usize::from(self.indices[pixel]))
            .copied()
            .unwrap_or(Rgba::TRANSPARENT)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.area.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.area.height)?;

        Some(y as usize * self.area.width as usize + x as usize)
    }

    fn write(&mut self, x: i32, y: i32, color: u16) {
        if let Some(pixel) = self.index(x, y) {
            self.set(pixel, color, u8::MAX);
        }
    }

    fn set(&mut self, pixel: usize, color: u16, shade: u8) {
        self.indices[pixel] = color;
        self.shades[pixel] = shade;

        if !self.overlay.is_empty() {
            self.overlay.remove(&pixel);
        }
    }

    /// Draws image palette index `source` shaded by `shader`; a transparent source pixel draws nothing and a
    /// translucent color blends over the pixel into the overlay.
    fn draw(
        &mut self,
        x: i32,
        y: i32,
        source: u16,
        shader: RowShader<'_>,
        palette: &ShadedPalette,
    ) {
        if palette
            .colors()
            .get(usize::from(source))
            .is_none_or(|color| color.a == 0)
        {
            return;
        }

        let Some(pixel) = self.index(x, y) else {
            return;
        };
        let (index, shade) = shader.apply(source);
        let Some(&color) = palette.row(shade).get(usize::from(index)) else {
            return;
        };

        if color.a == u8::MAX {
            self.set(pixel, index, shade);

            return;
        }

        let below = self.resolve(pixel, palette);

        self.overlay.insert(pixel, color.blend_over(below));
        self.indices[pixel] = Self::NO_INDEX;
    }

    fn draw_line(&mut self, line: Line, color: u16) {
        let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
        let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();

        if dx == 0 && dy == 0 {
            self.write(line.x0, line.y0, color);

            return;
        }

        let step_x = match line.x0.cmp(&line.x1) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => -1,
            std::cmp::Ordering::Equal => 0,
        };
        let step_y = match line.y0.cmp(&line.y1) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => -1,
            std::cmp::Ordering::Equal => 0,
        };
        let horizontal = dx >= dy;
        let (
            major_start,
            minor_start,
            major_step,
            minor_step,
            major_delta,
            minor_delta,
            major_limit,
            minor_limit,
        ) = if horizontal {
            (
                line.x0,
                line.y0,
                step_x,
                step_y,
                dx,
                dy,
                i64::from(self.area.width),
                i64::from(self.area.height),
            )
        } else {
            (
                line.y0,
                line.x0,
                step_y,
                step_x,
                dy,
                dx,
                i64::from(self.area.height),
                i64::from(self.area.width),
            )
        };
        let Some((first, last)) =
            Self::find_axis_steps(major_start, major_step, major_delta, major_limit)
        else {
            return;
        };
        let Some((first, last)) = Self::find_minor_steps(
            first,
            last,
            minor_start,
            minor_step,
            minor_limit,
            major_delta,
            minor_delta,
        ) else {
            return;
        };
        let initial_error = major_delta / 2;
        let (minor_count, mut error) =
            Self::advance_bresenham(first, major_delta, minor_delta, initial_error);
        let mut major = i32::try_from(i64::from(major_start) + i64::from(major_step) * first)
            .unwrap_or_default();
        let mut minor = i32::try_from(i64::from(minor_start) + i64::from(minor_step) * minor_count)
            .unwrap_or_default();

        for _ in first..=last {
            if horizontal {
                self.write(major, minor, color);
            } else {
                self.write(minor, major, color);
            }

            major += major_step;
            error -= minor_delta;
            if error < 0 {
                minor += minor_step;
                error += major_delta;
            }
        }
    }

    fn find_axis_steps(start: i32, step: i32, delta: i64, limit: i64) -> Option<(i64, i64)> {
        let start = i64::from(start);
        let (first, last) = match step.cmp(&0) {
            std::cmp::Ordering::Greater => ((-start).max(0), (limit - 1 - start).min(delta)),
            std::cmp::Ordering::Less => ((start - limit + 1).max(0), start.min(delta)),
            std::cmp::Ordering::Equal => {
                if start < 0 || start >= limit {
                    return None;
                }

                (0, 0)
            }
        };

        (first <= last).then_some((first, last))
    }

    fn find_minor_steps(
        mut first: i64,
        mut last: i64,
        start: i32,
        step: i32,
        limit: i64,
        major_delta: i64,
        minor_delta: i64,
    ) -> Option<(i64, i64)> {
        if step == 0 {
            return (start >= 0 && i64::from(start) < limit).then_some((first, last));
        }

        let initial_error = major_delta / 2;
        let value_at = |step_index| {
            let (count, _) =
                Self::advance_bresenham(step_index, major_delta, minor_delta, initial_error);
            let coordinate = i64::from(start) + i64::from(step) * count;

            if step < 0 { -coordinate } else { coordinate }
        };
        let (first_target, end_target) = if step < 0 { (1 - limit, 1) } else { (0, limit) };

        first = Self::find_minor_step(first, last, first_target, &value_at);
        if first > last {
            return None;
        }

        last = Self::find_minor_step(first, last, end_target, &value_at) - 1;

        (first <= last).then_some((first, last))
    }

    fn find_minor_step(mut first: i64, last: i64, target: i64, value: &impl Fn(i64) -> i64) -> i64 {
        let mut end = last + 1;

        while first < end {
            let middle = first + (end - first) / 2;

            if value(middle) >= target {
                end = middle;
            } else {
                first = middle + 1;
            }
        }

        first
    }

    fn advance_bresenham(
        step: i64,
        major_delta: i64,
        minor_delta: i64,
        initial_error: i64,
    ) -> (i64, i64) {
        let (quotient, remainder) = Self::divide_product(step, minor_delta, major_delta);
        let extra = i64::from(remainder > initial_error);
        let count = quotient + extra;
        let error = initial_error + extra * major_delta - remainder;

        (count, error)
    }

    /// Avoids overflowing `value * factor`.
    fn divide_product(value: i64, factor: i64, divisor: i64) -> (i64, i64) {
        let mut quotient = 0;
        let mut addend_quotient = value / divisor;
        let mut addend = value % divisor;
        let mut bits = factor;
        let mut remainder = 0;

        while bits != 0 {
            if bits & 1 != 0 {
                quotient += addend_quotient;
                remainder += addend;
                if remainder >= divisor {
                    remainder -= divisor;
                    quotient += 1;
                }
            }

            bits >>= 1;
            if bits != 0 {
                addend_quotient *= 2;
                addend *= 2;
                if addend >= divisor {
                    addend -= divisor;
                    addend_quotient += 1;
                }
            }
        }

        (quotient, remainder)
    }

    fn visible_rows(&self, top: i32, height: u32) -> (i32, i32) {
        let bottom = top.saturating_add(i32::try_from(height).unwrap_or(i32::MAX));
        let limit = i32::try_from(self.area.height).unwrap_or(i32::MAX);

        (top.max(0), bottom.min(limit))
    }
}

impl SourceImage {
    fn memory(&self) -> usize {
        size_of_val(self.pixels.as_slice())
    }

    fn read(&self, x: i32, y: i32) -> Option<u16> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.height)?;

        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Wrapped coordinates are finite, nonnegative and below the image dimensions"
    )]
    fn read_modulo(&self, x: f64, y: f64) -> Option<u16> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }

        let x = x.rem_euclid(f64::from(self.width)).floor() as u32;
        let y = y.rem_euclid(f64::from(self.height)).floor() as u32;

        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }
}

impl LightTable {
    fn memory(&self) -> usize {
        size_of_val(self.entries.as_slice())
    }
}

/// The shading of one drawn entry, whose shade is fixed.
#[derive(Clone, Copy)]
enum RowShader<'a> {
    Multiply(u8),
    /// The light table row the entry's shade selects.
    Table(&'a [u16]),
}

impl<'a> Shader<'a> {
    /// The shading of an entry with `shade`; a light table's row `shade * levels / 256`.
    fn select(self, shade: u8, palette_len: usize) -> RowShader<'a> {
        match self {
            Self::Multiply => RowShader::Multiply(shade),
            Self::Table { entries, levels } => {
                let level = u32::from(shade) * levels / 256;
                let start = level as usize * palette_len;

                RowShader::Table(&entries[start..start + palette_len])
            }
        }
    }
}

impl RowShader<'_> {
    /// The back-buffer index and shade of image palette index `source`.
    fn apply(self, source: u16) -> (u16, u8) {
        match self {
            Self::Multiply(shade) => (source, shade),
            Self::Table(row) => (
                row.get(usize::from(source))
                    .copied()
                    .unwrap_or(CanvasEntry::NO_INDEX),
                u8::MAX,
            ),
        }
    }
}

impl CanvasRegion {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Window sizes are positive and within the terminal size limit"
    )]
    #[must_use]
    pub fn text_size(&self) -> TerminalSize {
        TerminalSize::new(self.width.round() as u32, self.text_height.round() as u32)
    }
}

impl CanvasScene {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            placements: Vec::new(),
            dock: DockSide::Top,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.placements.is_empty()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region(&self, window: TerminalSize) -> CanvasRegion {
        self.region_for(window.width as f32, window.height as f32)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region_for(&self, width: f32, height: f32) -> CanvasRegion {
        let limit = (height - 24.0).max(0.0);
        let region_height = self
            .placements
            .iter()
            .map(|canvas| canvas.area.y as f32 + canvas.area.height as f32 * canvas.scale)
            .fold(0.0_f32, f32::max)
            .clamp(0.0, limit);
        let text_height = height - region_height;
        let (y, text_y) = match self.dock {
            DockSide::Top => (0.0, region_height),
            DockSide::Bottom => (text_height, 0.0),
        };

        CanvasRegion {
            y,
            width,
            height: region_height,
            text_y,
            text_height,
        }
    }

    /// `pixel_ratio` is image pixels per UI pixel.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Image coordinates are clamped to the image before conversion"
    )]
    pub fn compose(&self, rgba: &mut [u8], width: u32, height: u32, pixel_ratio: f32) {
        let region = self.region_for(width as f32 / pixel_ratio, height as f32 / pixel_ratio);
        let region_top = region.y * pixel_ratio;
        let region_bottom = region_top + region.height * pixel_ratio;

        for canvas in &self.placements {
            let pixel_size = canvas.scale * pixel_ratio;
            let left = canvas.area.x as f32 * pixel_ratio;
            let top = region_top + canvas.area.y as f32 * pixel_ratio;
            let right = (left + canvas.area.width as f32 * pixel_size).min(width as f32);
            let bottom = (top + canvas.area.height as f32 * pixel_size).min(region_bottom);

            for y in top.max(region_top).max(0.0).round() as u32..bottom.max(0.0).round() as u32 {
                let row =
                    (((y as f32 + 0.5 - top) / pixel_size) as u32).min(canvas.area.height - 1);

                for x in left.max(0.0).round() as u32..right.max(0.0).round() as u32 {
                    let column =
                        (((x as f32 + 0.5 - left) / pixel_size) as u32).min(canvas.area.width - 1);
                    let color =
                        canvas.pixels[row as usize * canvas.area.width as usize + column as usize];

                    if color.a == 0 {
                        continue;
                    }

                    let offset = (y as usize * width as usize + x as usize) * 4;
                    let target = &mut rgba[offset..offset + 4];
                    let below = Rgba {
                        r: target[0],
                        g: target[1],
                        b: target[2],
                        a: target[3],
                    };
                    let result = if color.a == u8::MAX {
                        color
                    } else {
                        color.blend_over(below)
                    };

                    target.copy_from_slice(&[result.r, result.g, result.b, result.a]);
                }
            }
        }
    }
}
