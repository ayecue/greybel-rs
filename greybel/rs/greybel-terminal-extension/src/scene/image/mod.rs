mod color;
mod copy;
mod line;
mod palette;
mod pixels;

use std::collections::BTreeMap;
use std::sync::Arc;

pub use color::Rgba;
pub(crate) use palette::ShadedPalette;
pub(crate) use pixels::PixelIndices;

use crate::{Area, BlendPixel, Command, CommandError, Point};

/// Palette indices, a byte each until a command writes an index of 256 or more, and shades only after a shaded
/// drawing; the overlay stores the blended color of each pixel a translucent color was drawn over.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneImage {
    width: u32,
    height: u32,
    /// The pixel, from its top left, that the sprites and billboards following the image place at their position.
    pivot: Option<Point>,
    indices: PixelIndices,
    /// Each pixel's shade; `None` while every pixel is unshaded.
    shades: Option<Vec<u8>>,
    overlay: BTreeMap<usize, Rgba>,
    colors: Option<Arc<[Rgba]>>,
}

/// An `Image` or `ShadedImage` command's image.
pub(crate) struct ImageUpload<'a> {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    pub pivot: Option<Point>,
    pub pixels: &'a [u16],
    pub is_wide: bool,
    pub shades: &'a [u8],
    pub blends: &'a [BlendPixel],
}

impl ImageUpload<'_> {
    /// Checks the shades and blends of an image of `count` pixels.
    pub(crate) fn check_additions(&self, count: usize) -> Result<(), CommandError> {
        if !self.shades.is_empty() && self.shades.len() != count {
            return Err(CommandError::ShadeCount {
                target: count,
                actual: self.shades.len(),
            });
        }

        let mut next = 0;

        for blend in self.blends {
            if (blend.pixel as usize) < next || blend.pixel as usize >= count {
                return Err(CommandError::BlendPixel {
                    pixel: blend.pixel,
                    count,
                });
            }

            if Rgba::from_rgba(blend.color).a == 0 {
                return Err(CommandError::BlendAlpha(blend.pixel));
            }

            next = blend.pixel as usize + 1;
        }

        Ok(())
    }
}

impl SceneImage {
    /// Bytes per pixel of the texture the image is drawn into.
    pub const COLOR_MEMORY: usize = size_of::<Rgba>();
    pub const OVERLAY_MEMORY: usize = size_of::<u32>() + size_of::<Rgba>();
    pub const SHADE_MEMORY: usize = size_of::<u8>();

    pub(crate) fn create(upload: &ImageUpload<'_>) -> Self {
        let mut indices = PixelIndices::new(upload.pixels);

        if upload.is_wide {
            indices.widen();
        }

        Self {
            width: upload.width,
            height: upload.height,
            pivot: upload.pivot,
            indices,
            shades: (!upload.shades.is_empty()).then(|| upload.shades.to_vec()),
            overlay: upload
                .blends
                .iter()
                .map(|blend| (blend.pixel as usize, Rgba::from_rgba(blend.color)))
                .collect(),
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

    /// Palette colors its upload needs: one past its largest index, and 257 for an `Image` of wide indices that are
    /// all below 256.
    pub(crate) fn palette_need(&self) -> usize {
        let mut need = 0;

        self.indices
            .for_each(|_, index| need = need.max(usize::from(index) + 1));

        if self.indices.is_wide() && need <= 256 && !self.has_drawing() {
            257
        } else {
            need
        }
    }

    /// Whether drawing added shades or blends, which only a `ShadedImage` uploads.
    fn has_drawing(&self) -> bool {
        self.shades.is_some() || !self.overlay.is_empty()
    }

    /// Uploads its indices and pivot, widened as they are, with its shades and blends.
    pub(crate) fn to_commands(&self, id: u32) -> Vec<Command> {
        let mut pixels = Vec::with_capacity(self.pixel_count());

        self.indices.for_each(|_, index| pixels.push(index));

        if self.has_drawing() {
            return vec![Command::ShadedImage {
                image: id,
                width: self.width,
                height: self.height,
                has_pivot: self.pivot.is_some(),
                pivot: self.pivot.unwrap_or(Point { x: 0.0, y: 0.0 }),
                is_wide: self.indices.is_wide(),
                pixels,
                shades: self.shades.clone().unwrap_or_default(),
                blends: self
                    .overlay
                    .iter()
                    .map(|(&pixel, color)| BlendPixel {
                        pixel: u32::try_from(pixel)
                            .expect("an image has at most 1024 × 1024 pixels"),
                        color: color.to_rgba(),
                    })
                    .collect(),
            }];
        }

        let first = pixels.first().copied().unwrap_or_default();
        let is_widened = self.indices.is_wide() && !PixelIndices::needs_wide(&pixels);

        if is_widened && let Some(pixel) = pixels.first_mut() {
            *pixel = 256;
        }

        let mut commands = vec![Command::Image {
            image: id,
            width: self.width,
            height: self.height,
            has_pivot: self.pivot.is_some(),
            pivot: self.pivot.unwrap_or(Point { x: 0.0, y: 0.0 }),
            pixels,
        }];

        if is_widened {
            commands.push(Command::Patch {
                image: id,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                pixels: vec![first],
            });
        }

        commands
    }

    pub(crate) const fn set_pivot(&mut self, pivot: Point) {
        self.pivot = Some(pivot);
    }

    /// Whether the image stores 2 bytes per index.
    #[must_use]
    pub const fn is_wide(&self) -> bool {
        self.indices.is_wide()
    }

    #[must_use]
    pub const fn has_shades(&self) -> bool {
        self.shades.is_some()
    }

    #[must_use]
    pub fn memory(&self) -> usize {
        self.pixel_count()
            * (PixelIndices::index_memory(self.is_wide())
                + Self::COLOR_MEMORY
                + if self.has_shades() {
                    Self::SHADE_MEMORY
                } else {
                    0
                })
            + self.overlay.len() * Self::OVERLAY_MEMORY
    }

    /// The memory of the uploaded image, whose pixels, shades and blends may not match its size.
    pub(crate) fn compute_upload_memory(upload: &ImageUpload<'_>) -> usize {
        let is_wide = upload.is_wide || PixelIndices::needs_wide(upload.pixels);
        let shade_memory = if upload.shades.is_empty() {
            0
        } else {
            Self::SHADE_MEMORY
        };

        upload.width as usize
            * upload.height as usize
            * (PixelIndices::index_memory(is_wide) + Self::COLOR_MEMORY + shade_memory)
            + upload.blends.len() * Self::OVERLAY_MEMORY
    }

    /// The bytes [`Self::prepare`] adds for these needs.
    pub(crate) fn compute_growth(&self, is_wide: bool, is_shaded: bool) -> usize {
        let index_growth = if is_wide && !self.is_wide() {
            PixelIndices::index_memory(true) - PixelIndices::index_memory(false)
        } else {
            0
        };
        let shade_growth = if is_shaded && !self.has_shades() {
            Self::SHADE_MEMORY
        } else {
            0
        };

        self.pixel_count() * (index_growth + shade_growth)
    }

    /// Widens the indices for an index of 256 or more and adds unshaded shades for a shaded drawing.
    pub(crate) fn prepare(&mut self, is_wide: bool, is_shaded: bool) {
        if is_wide {
            self.indices.widen();
        }

        if is_shaded && self.shades.is_none() {
            self.shades = Some(vec![u8::MAX; self.pixel_count()]);
        }
    }

    fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }

    /// The pixels' colors, row by row, with `palette`; cached until the image or, through
    /// [`Self::clear_colors`], the palette changes.
    pub(crate) fn resolve(&mut self, palette: &ShadedPalette) -> Arc<[Rgba]> {
        if let Some(colors) = &self.colors {
            return Arc::clone(colors);
        }

        let mut row_shade = u8::MAX;
        let mut row = palette.colors();
        let mut colors: Vec<Rgba> = Vec::with_capacity(self.pixel_count());
        let shades = self.shades.as_deref();

        self.indices.for_each(|pixel, index| {
            let shade = shades.map_or(u8::MAX, |shades| shades[pixel]);

            if shade != row_shade {
                row = palette.row(shade);
                row_shade = shade;
            }

            colors.push(
                row.get(usize::from(index))
                    .copied()
                    .unwrap_or(Rgba::TRANSPARENT),
            );
        });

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
        self.indices.replace(pixels);

        if let Some(shades) = &mut self.shades {
            shades.fill(u8::MAX);
        }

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

    fn find_shade(&self, pixel: usize) -> u8 {
        self.shades.as_ref().map_or(u8::MAX, |shades| shades[pixel])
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

    /// Without shades `shade` is 255: a shaded drawing adds them first.
    fn set(&mut self, pixel: usize, color: u16, shade: u8) {
        self.indices.set(pixel, color);

        if let Some(shades) = &mut self.shades {
            shades[pixel] = shade;
        } else {
            debug_assert_eq!(shade, u8::MAX, "an unshaded image takes unshaded pixels");
        }

        if !self.overlay.is_empty() {
            self.overlay.remove(&pixel);
        }
    }

    fn to_offset(value: usize) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }
}
