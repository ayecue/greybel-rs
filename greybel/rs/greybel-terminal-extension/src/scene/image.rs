use std::collections::BTreeMap;
use std::sync::Arc;

use super::shaded_palette::ShadedPalette;
use crate::{Area, Column, Line, Point, Rgba, Span};

/// An image's pixels as palette indices with a shade each, so a palette change recolors them when they are resolved.
/// Drawing a translucent color, or a source pixel that has one, stores the blended color by pixel instead.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneImage {
    width: u32,
    height: u32,
    /// The pixel, from its top left, that the sprites and billboards following the image place at their position.
    pivot: Option<Point>,
    /// A palette index per pixel, `NO_INDEX` where the pixel is transparent or `overlay` has its color.
    indices: Vec<u16>,
    /// The multiply shade of each pixel's index; 255 for unshaded pixels.
    shades: Vec<u8>,
    overlay: BTreeMap<usize, Rgba>,
    /// The pixels' colors with the palette of their last resolution, until a change.
    colors: Option<Arc<[Rgba]>>,
}

/// One pixel read from a source image.
#[derive(Clone, Copy)]
enum Texel {
    Index { index: u16, shade: u8 },
    Color(Rgba),
}

impl SceneImage {
    const NO_INDEX: u16 = u16::MAX;
    /// Bytes per overlay pixel: its position and color.
    pub const OVERLAY_MEMORY: usize = size_of::<u32>() + size_of::<Rgba>();
    /// Bytes per pixel: its index and shade, and its color in the texture.
    pub const PIXEL_MEMORY: usize = size_of::<u16>() + size_of::<u8>() + size_of::<Rgba>();

    pub(crate) fn new(width: u32, height: u32, pivot: Option<Point>, pixels: &[u16]) -> Self {
        Self {
            width,
            height,
            pivot,
            indices: pixels.to_vec(),
            shades: vec![u8::MAX; pixels.len()],
            overlay: BTreeMap::new(),
            colors: None,
        }
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub const fn pivot(&self) -> Option<Point> {
        self.pivot
    }

    pub(crate) const fn set_pivot(&mut self, pivot: Point) {
        self.pivot = Some(pivot);
    }

    #[must_use]
    pub fn memory(&self) -> usize {
        Self::size_memory(self.width, self.height) + self.overlay.len() * Self::OVERLAY_MEMORY
    }

    pub(crate) fn size_memory(width: u32, height: u32) -> usize {
        width as usize * height as usize * Self::PIXEL_MEMORY
    }

    /// The pixels' colors, row by row, with `palette`; cached until the image or, through
    /// [`Self::clear_colors`], the palette changes.
    pub(crate) fn resolve(&mut self, palette: &ShadedPalette) -> Arc<[Rgba]> {
        if let Some(colors) = &self.colors {
            return Arc::clone(colors);
        }

        let mut row_shade = u8::MAX;
        let mut row = palette.colors();
        let mut colors: Vec<Rgba> = Vec::with_capacity(self.indices.len());

        for (&index, &shade) in self.indices.iter().zip(&self.shades) {
            if shade != row_shade {
                row = palette.row(shade);
                row_shade = shade;
            }

            colors.push(
                row.get(usize::from(index))
                    .copied()
                    .unwrap_or(Rgba::TRANSPARENT),
            );
        }

        for (&pixel, &color) in &self.overlay {
            colors[pixel] = color;
        }

        let colors: Arc<[Rgba]> = Arc::from(colors);

        self.colors = Some(Arc::clone(&colors));

        colors
    }

    pub(crate) fn clear_colors(&mut self) {
        self.colors = None;
    }

    pub(crate) fn replace_pixels(&mut self, pixels: &[u16]) {
        self.indices.copy_from_slice(pixels);
        self.shades.fill(u8::MAX);
        self.overlay.clear();
        self.colors = None;
    }

    pub(crate) fn patch(&mut self, area: Area, pixels: &[u16]) {
        for (index, &color) in pixels.iter().enumerate() {
            let x = area
                .x
                .saturating_add(Self::to_offset(index % area.width as usize));
            let y = area
                .y
                .saturating_add(Self::to_offset(index / area.width as usize));

            self.write(x, y, color);
        }

        self.colors = None;
    }

    pub(crate) fn fill(&mut self, area: Area, color: u16) {
        let left = area.x.max(0);
        let top = area.y.max(0);
        let right = (i64::from(area.x) + i64::from(area.width)).min(i64::from(self.width));
        let bottom = (i64::from(area.y) + i64::from(area.height)).min(i64::from(self.height));

        for y in i64::from(top)..bottom {
            for x in i64::from(left)..right {
                self.write(
                    i32::try_from(x).unwrap_or(i32::MAX),
                    i32::try_from(y).unwrap_or(i32::MAX),
                    color,
                );
            }
        }

        self.colors = None;
    }

    pub(crate) fn blit(
        &mut self,
        source: &Self,
        area: Area,
        source_area: Area,
        shade: u8,
        palette: &ShadedPalette,
    ) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let first_column = (-i64::from(area.x)).max(0);
        let last_column = i64::from(area.width).min(i64::from(self.width) - i64::from(area.x));
        let first_row = (-i64::from(area.y)).max(0);
        let last_row = i64::from(area.height).min(i64::from(self.height) - i64::from(area.y));

        for row in first_row..last_row {
            let source_y = source_area.y.saturating_add(Self::scale_offset(
                row,
                source_area.height,
                area.height,
            ));

            for column in first_column..last_column {
                let source_x = source_area.x.saturating_add(Self::scale_offset(
                    column,
                    source_area.width,
                    area.width,
                ));

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(
                        i32::try_from(i64::from(area.x) + column).unwrap_or(i32::MAX),
                        i32::try_from(i64::from(area.y) + row).unwrap_or(i32::MAX),
                        texel,
                        shade,
                        palette,
                    );
                }
            }
        }

        self.colors = None;
    }

    pub(crate) fn draw_columns(
        &mut self,
        source: &Self,
        columns: &[Column],
        palette: &ShadedPalette,
    ) {
        let source_height = i64::from(source.height);

        for column in columns {
            let Ok(source_x) = i32::try_from(column.source_x) else {
                continue;
            };
            let (top, bottom) = self.visible_rows(column.top, column.height);

            for y in top..bottom {
                let position = i64::from(column.v)
                    + i64::from(column.dv) * (i64::from(y) - i64::from(column.top));
                let source_y =
                    i32::try_from((position >> 16).rem_euclid(source_height)).unwrap_or(0);

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(column.x, y, texel, column.shade, palette);
                }
            }
        }

        self.colors = None;
    }

    pub(crate) fn draw_spans(&mut self, source: &Self, spans: &[Span], palette: &ShadedPalette) {
        let right = i32::try_from(self.width).unwrap_or(i32::MAX);
        let bottom = i32::try_from(self.height).unwrap_or(i32::MAX);
        let source_width = i64::from(source.width);
        let source_height = i64::from(source.height);

        for span in spans {
            if span.y < 0 || span.y >= bottom {
                continue;
            }

            let first = span.x1.max(0);
            let end = span.x2.min(right);

            for x in first..end {
                let offset = i64::from(x) - i64::from(span.x1);
                let u = i64::from(span.u) + i64::from(span.du) * offset;
                let v = i64::from(span.v) + i64::from(span.dv) * offset;
                let source_x = i32::try_from((u >> 16).rem_euclid(source_width)).unwrap_or(0);
                let source_y = i32::try_from((v >> 16).rem_euclid(source_height)).unwrap_or(0);

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(x, span.y, texel, span.shade, palette);
                }
            }
        }

        self.colors = None;
    }

    pub(crate) fn draw_lines(&mut self, lines: &[Line]) {
        for line in lines {
            self.draw_line(*line);
        }

        self.colors = None;
    }

    fn read(&self, x: i32, y: i32) -> Option<Texel> {
        let pixel = self.index(x, y)?;
        let index = self.indices[pixel];

        if index == Self::NO_INDEX {
            return self.overlay.get(&pixel).copied().map(Texel::Color);
        }

        Some(Texel::Index {
            index,
            shade: self.shades[pixel],
        })
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.height)?;

        Some(y as usize * self.width as usize + x as usize)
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

    /// The color pixel `pixel` shows with `palette`.
    fn resolve_pixel(&self, pixel: usize, palette: &ShadedPalette) -> Rgba {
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

    /// Draws `texel` darkened by `shade`; a transparent texel draws nothing and a translucent color blends over the
    /// pixel into the overlay.
    fn draw(&mut self, x: i32, y: i32, texel: Texel, shade: u8, palette: &ShadedPalette) {
        let Some(pixel) = self.index(x, y) else {
            return;
        };

        match texel {
            Texel::Index {
                index,
                shade: texel_shade,
            } => {
                let Some(&color) = palette.colors().get(usize::from(index)) else {
                    return;
                };

                if color.a == 0 {
                    return;
                }

                let shade = Self::combine_shades(texel_shade, shade);

                if color.a == u8::MAX {
                    self.set(pixel, index, shade);

                    return;
                }

                let below = self.resolve_pixel(pixel, palette);

                self.overlay.insert(
                    pixel,
                    palette.row(shade)[usize::from(index)].blend_over(below),
                );
                self.indices[pixel] = Self::NO_INDEX;
            }
            Texel::Color(color) => {
                if color.a == 0 {
                    return;
                }

                let color = color.darken(shade);
                let color = if color.a == u8::MAX {
                    color
                } else {
                    color.blend_over(self.resolve_pixel(pixel, palette))
                };

                self.overlay.insert(pixel, color);
                self.indices[pixel] = Self::NO_INDEX;
            }
        }
    }

    /// The shade of a source pixel shaded `first` drawn with shade `second`.
    fn combine_shades(first: u8, second: u8) -> u8 {
        match (first, second) {
            (u8::MAX, shade) | (shade, u8::MAX) => shade,
            _ => u8::try_from((u16::from(first) * u16::from(second) + 127) / 255).unwrap_or(0),
        }
    }

    fn draw_line(&mut self, line: Line) {
        let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
        let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();

        if dx == 0 && dy == 0 {
            self.write(line.x0, line.y0, line.color);

            return;
        }

        let step_x = Self::step(line.x0, line.x1);
        let step_y = Self::step(line.y0, line.y1);
        let horizontal = dx >= dy;
        let (major_start, minor_start, major_step, minor_step, major_delta, minor_delta) =
            if horizontal {
                (line.x0, line.y0, step_x, step_y, dx, dy)
            } else {
                (line.y0, line.x0, step_y, step_x, dy, dx)
            };
        let (major_limit, minor_limit) = if horizontal {
            (i64::from(self.width), i64::from(self.height))
        } else {
            (i64::from(self.height), i64::from(self.width))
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
                self.write(major, minor, line.color);
            } else {
                self.write(minor, major, line.color);
            }

            major += major_step;
            error -= minor_delta;
            if error < 0 {
                minor += minor_step;
                error += major_delta;
            }
        }
    }

    const fn step(from: i32, to: i32) -> i32 {
        if from < to {
            1
        } else if from > to {
            -1
        } else {
            0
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
        let limit = i32::try_from(self.height).unwrap_or(i32::MAX);

        (top.max(0), bottom.min(limit))
    }

    fn to_offset(value: usize) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }

    /// Nearest-neighbour sampling.
    fn scale_offset(offset: i64, source: u32, target: u32) -> i32 {
        let source_offset =
            u64::try_from(offset).unwrap_or(0) * u64::from(source) / u64::from(target.max(1));

        i32::try_from(source_offset).unwrap_or(i32::MAX)
    }
}
