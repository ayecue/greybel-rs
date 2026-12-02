use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Area, Column, Command, CommandError, DockSide, Line, Rgba, Span, TerminalSize};

/// The canvas entries, images and palette of one terminal, changed by the drawing commands in the order a program prints
/// them. Drawing goes to each canvas's hidden buffer; `present` makes it the shown one.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasLayer {
    palette: Vec<Rgba>,
    entries: BTreeMap<u32, CanvasEntry>,
    images: BTreeMap<u32, SourceImage>,
    dock: DockSide,
}

#[derive(Debug, Clone, PartialEq)]
struct CanvasEntry {
    area: Area,
    scale: f32,
    buffer: Vec<Rgba>,
    front: Option<Arc<[Rgba]>>,
    version: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct SourceImage {
    width: u32,
    height: u32,
    pixels: Vec<Rgba>,
}

/// The shown canvas placements at one moment, in id order, cheap to clone and store per frame.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasScene {
    pub placements: Vec<CanvasPlacement>,
    pub dock: DockSide,
}

/// The full-width region and the text rectangle left in one terminal window, in UI pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasRegion {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text_y: f32,
    pub text_height: f32,
}

/// A shown canvas: `area` is its position in UI pixels from the region's top left and its size in canvas pixels,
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
            palette: Vec::new(),
            entries: BTreeMap::new(),
            images: BTreeMap::new(),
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
    /// Bytes of canvas buffers and images one terminal may use.
    pub const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
    pub const PALETTE_LIMIT: usize = 4096;
    pub const SCALE_LIMIT: u32 = 16 * Command::SCALE_UNIT;
    pub const SIZE_LIMIT: u32 = 4096;

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Executes a drawing command; other commands change nothing.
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
            Command::Present { canvas } => self.present(*canvas),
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

    /// Bytes the canvas buffers and images use, counted against `MEMORY_LIMIT`.
    #[must_use]
    pub fn memory(&self) -> usize {
        self.entries
            .values()
            .map(CanvasEntry::memory)
            .sum::<usize>()
            + self.images.values().map(SourceImage::memory).sum::<usize>()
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

        self.palette = colors.iter().copied().map(Rgba::from_rgba).collect();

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

        self.check_memory(count * 2 * size_of::<Rgba>(), previous)?;
        self.entries.insert(
            id,
            CanvasEntry {
                area,
                scale,
                buffer: vec![Rgba::TRANSPARENT; count],
                front: None,
                version,
            },
        );

        Ok(())
    }

    fn replace_pixels(&mut self, id: u32, pixels: &[u16]) -> Result<(), CommandError> {
        let canvas = self
            .entries
            .get(&id)
            .ok_or(CommandError::MissingCanvas(id))?;
        let colors = Self::decode(&self.palette, pixels, canvas.buffer.len())?;

        self.find_canvas(id)?.buffer = colors;

        Ok(())
    }

    fn patch(&mut self, id: u32, area: Area, pixels: &[u16]) -> Result<(), CommandError> {
        let colors = Self::decode(
            &self.palette,
            pixels,
            Self::pixel_count(area.width, area.height),
        )?;
        let canvas = self.find_canvas(id)?;

        for (index, color) in colors.into_iter().enumerate() {
            let x = area.x + Self::to_offset(index % area.width as usize);
            let y = area.y + Self::to_offset(index / area.width as usize);

            canvas.write(x, y, color);
        }

        Ok(())
    }

    fn fill(&mut self, id: u32, area: Area, color: u16) -> Result<(), CommandError> {
        let color = Self::find_color(&self.palette, color)?;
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

        self.check_memory(count * size_of::<Rgba>(), previous)?;

        let pixels = Self::decode(&self.palette, pixels, count)?;

        self.images.insert(
            id,
            SourceImage {
                width,
                height,
                pixels,
            },
        );

        Ok(())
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

        if target.width == 0 || target.height == 0 {
            return Ok(());
        }

        for row in 0..target.height {
            let source_y = source.y + Self::scale_offset(row, source.height, target.height);

            for column in 0..target.width {
                let source_x = source.x + Self::scale_offset(column, source.width, target.width);

                if let Some(color) = image.read(source_x, source_y) {
                    canvas.draw(
                        target.x + Self::to_offset(column as usize),
                        target.y + Self::to_offset(row as usize),
                        color,
                        shade,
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
        let source_x = |column: &Column| i32::try_from(column.source_x).unwrap_or(i32::MAX);

        for column in columns {
            let (top, bottom) = canvas.visible_rows(column.top, column.height);

            for y in top..bottom {
                let row = u32::try_from(y - column.top).unwrap_or(0);
                let source_y = Self::scale_offset(row, image.height, column.height);

                if let Some(color) = image.read(source_x(column), source_y) {
                    canvas.draw(column.x, y, color, column.shade);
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
        let right = i32::try_from(canvas.area.width).unwrap_or(i32::MAX);

        for span in spans {
            if span.y < 0 || span.y >= i32::try_from(canvas.area.height).unwrap_or(i32::MAX) {
                continue;
            }

            let first = span.x1.max(0);
            let end = span.x2.min(right);

            for x in first..end {
                let offset = f64::from(x) - f64::from(span.x1);
                let u = (f64::from(span.u) + f64::from(span.du) * offset) / Command::TEXTURE_UNIT;
                let v = (f64::from(span.v) + f64::from(span.dv) * offset) / Command::TEXTURE_UNIT;

                if let Some(color) = image.read_modulo(u, v) {
                    canvas.draw(x, span.y, color, span.shade);
                }
            }
        }

        Ok(())
    }

    fn draw_lines(&mut self, canvas_id: u32, lines: &[Line]) -> Result<(), CommandError> {
        let colors = lines
            .iter()
            .map(|line| Self::find_color(&self.palette, line.color))
            .collect::<Result<Vec<_>, _>>()?;
        let canvas = self.find_canvas(canvas_id)?;

        for (line, color) in lines.iter().zip(colors) {
            canvas.draw_line(*line, color);
        }

        Ok(())
    }

    fn present(&mut self, id: u32) -> Result<(), CommandError> {
        let canvas = self.find_canvas(id)?;

        canvas.front = Some(Arc::from(canvas.buffer.as_slice()));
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

    fn decode(palette: &[Rgba], pixels: &[u16], count: usize) -> Result<Vec<Rgba>, CommandError> {
        if pixels.len() != count {
            return Err(CommandError::PixelCount {
                target: count,
                actual: pixels.len(),
            });
        }

        pixels
            .iter()
            .map(|&index| Self::find_color(palette, index))
            .collect()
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

    /// The source offset that destination offset `offset` of `target` samples from `source`, nearest neighbour.
    fn scale_offset(offset: u32, source: u32, target: u32) -> i32 {
        let source_offset = u64::from(offset) * u64::from(source) / u64::from(target.max(1));

        i32::try_from(source_offset).unwrap_or(i32::MAX)
    }
}

impl CanvasEntry {
    fn memory(&self) -> usize {
        self.buffer.len() * 2 * size_of::<Rgba>()
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.area.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.area.height)?;

        Some(y as usize * self.area.width as usize + x as usize)
    }

    fn write(&mut self, x: i32, y: i32, color: Rgba) {
        if let Some(index) = self.index(x, y) {
            self.buffer[index] = color;
        }
    }

    /// Draws a shaded image pixel; transparent image pixels skip the canvas pixel.
    fn draw(&mut self, x: i32, y: i32, color: Rgba, shade: u8) {
        if color.a == 0 {
            return;
        }

        if let Some(index) = self.index(x, y) {
            let color = color.darken(shade);

            self.buffer[index] = if color.a == u8::MAX {
                color
            } else {
                color.blend_over(self.buffer[index])
            };
        }
    }

    fn draw_line(&mut self, line: Line, color: Rgba) {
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

    /// The inclusive major-axis step range whose coordinates are inside `0..limit`.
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

    /// Narrows a major-axis range to steps whose monotonic minor coordinate is visible.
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

    /// The first step in the inclusive range whose monotonic value is at least `target`.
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

    /// Minor advances and error at a major step, from `ceil((step * minor_delta - error) / major_delta)`.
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

    /// Quotient and remainder of `value * factor / divisor`, with 32 fixed iterations and no overflowing product.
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
        self.pixels.len() * size_of::<Rgba>()
    }

    fn read(&self, x: i32, y: i32) -> Option<Rgba> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.height)?;

        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }

    /// Samples the texel at the floor of each coordinate after wrapping it into the image.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Wrapped coordinates are finite, nonnegative and below the image dimensions"
    )]
    fn read_modulo(&self, x: f64, y: f64) -> Option<Rgba> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }

        let x = x.rem_euclid(f64::from(self.width)).floor() as u32;
        let y = y.rem_euclid(f64::from(self.height)).floor() as u32;

        Some(self.pixels[y as usize * self.width as usize + x as usize])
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

    /// Draws the docked region over an RGBA terminal image at `pixel_ratio` image pixels per UI pixel, nearest
    /// neighbour, blending pixels that aren't opaque.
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
