use std::collections::BTreeMap;
use std::sync::Arc;

use super::SceneLayer;
use crate::scene::image::SceneImage;
use crate::scene::shaded_palette::ShadedPalette;
use crate::{Area, Command, CommandError, Point, Rgba};

/// The image commands: the palette, uploads and pixel operations.
impl SceneLayer {
    pub(super) fn apply_image(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Palette { colors } => self.set_palette(colors),
            Command::Image {
                image,
                width,
                height,
                has_pivot,
                pivot,
                pixels,
            } => {
                if *has_pivot {
                    Self::check_point(*pivot)?;
                }

                self.upload_image(
                    *image,
                    [*width, *height],
                    has_pivot.then_some(*pivot),
                    pixels,
                )
            }
            Command::Pivot { image, x, y } => {
                let pivot = Point { x: *x, y: *y };

                Self::check_point(pivot)?;
                Self::find_image(&mut self.images, *image)?.set_pivot(pivot);

                Ok(())
            }
            Command::Frame { image, pixels } => {
                let target = Self::find_image(&mut self.images, *image)?;

                self.palette
                    .check_pixels(pixels, target.width() as usize * target.height() as usize)?;
                target.replace_pixels(pixels);

                Ok(())
            }
            Command::Patch {
                image,
                area,
                pixels,
            } => {
                self.palette
                    .check_pixels(pixels, area.width as usize * area.height as usize)?;
                Self::find_image(&mut self.images, *image)?.patch(*area, pixels);

                Ok(())
            }
            Command::Fill { image, area, color } => {
                self.palette.find_color(*color)?;
                Self::find_image(&mut self.images, *image)?.fill(*area, *color);

                Ok(())
            }
            Command::Blit {
                image,
                source,
                area,
                source_area,
                shade,
            } => self.draw(*image, *source, |target, source, palette| {
                target.blit(source, *area, *source_area, *shade, palette);
            }),
            Command::ColumnBatch {
                image,
                source,
                columns,
            } => self.draw(*image, *source, |target, source, palette| {
                target.draw_columns(source, columns, palette);
            }),
            Command::SpanBatch {
                image,
                source,
                spans,
            } => self.draw(*image, *source, |target, source, palette| {
                target.draw_spans(source, spans, palette);
            }),
            Command::LineBatch { image, lines } => {
                for line in lines {
                    self.palette.find_color(line.color)?;
                }

                Self::find_image(&mut self.images, *image)?.draw_lines(lines);

                Ok(())
            }
            Command::DestroyImage { image } => self.destroy_image(*image),
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn image(&self, id: u32) -> Option<&SceneImage> {
        self.images.get(&id)
    }

    /// The images' ids, ascending.
    pub fn image_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.images.keys().copied()
    }

    /// The colors of image `id` with the current palette.
    pub fn resolve_image(&mut self, id: u32) -> Option<Arc<[Rgba]>> {
        let palette = &self.palette;

        self.images.get_mut(&id).map(|image| image.resolve(palette))
    }

    fn set_palette(&mut self, colors: &[u32]) -> Result<(), CommandError> {
        if colors.len() > Self::PALETTE_LIMIT {
            return Err(CommandError::PaletteLimit(colors.len()));
        }

        self.palette = ShadedPalette::new(colors.iter().copied().map(Rgba::from_rgba).collect());

        for image in self.images.values_mut() {
            image.clear_colors();
        }

        Ok(())
    }

    fn upload_image(
        &mut self,
        id: u32,
        [width, height]: [u32; 2],
        pivot: Option<Point>,
        pixels: &[u16],
    ) -> Result<(), CommandError> {
        Self::check_size(width, height)?;

        if let Some(previous) = self.images.get(&id)
            && (previous.width() != width || previous.height() != height)
            && let Some(object) = self.find_user(id)
        {
            return Err(CommandError::ImageReplacement {
                image: id,
                object,
                width: previous.width(),
                height: previous.height(),
            });
        }

        let previous = self.images.get(&id).map_or(0, SceneImage::memory);

        self.check_memory(SceneImage::size_memory(width, height), previous)?;
        self.palette
            .check_pixels(pixels, width as usize * height as usize)?;
        self.images
            .insert(id, SceneImage::new(width, height, pivot, pixels));

        Ok(())
    }

    fn destroy_image(&mut self, id: u32) -> Result<(), CommandError> {
        if !self.images.contains_key(&id) {
            return Err(CommandError::MissingImage(id));
        }

        if let Some(object) = self.find_user(id) {
            return Err(CommandError::ImageUse { image: id, object });
        }

        self.images.remove(&id);

        Ok(())
    }

    /// The first object that draws from image `image`.
    fn find_user(&self, image: u32) -> Option<u32> {
        self.objects()
            .find(|(_, object)| object.image() == Some(image))
            .map(|(id, _)| id)
    }

    /// Draws from image `source` into image `target`, which may be the same image.
    fn draw(
        &mut self,
        target: u32,
        source: u32,
        draw: impl FnOnce(&mut SceneImage, &SceneImage, &ShadedPalette),
    ) -> Result<(), CommandError> {
        Self::check_image(&self.images, source)?;

        let mut target_image = self
            .images
            .remove(&target)
            .ok_or(CommandError::MissingImage(target))?;

        match self.images.get(&source) {
            Some(source_image) => draw(&mut target_image, source_image, &self.palette),
            None => {
                let copy = target_image.clone();

                draw(&mut target_image, &copy, &self.palette);
            }
        }

        self.images.insert(target, target_image);

        Ok(())
    }

    fn find_image(
        images: &mut BTreeMap<u32, SceneImage>,
        id: u32,
    ) -> Result<&mut SceneImage, CommandError> {
        images.get_mut(&id).ok_or(CommandError::MissingImage(id))
    }

    pub(super) fn check_image(
        images: &BTreeMap<u32, SceneImage>,
        id: u32,
    ) -> Result<&SceneImage, CommandError> {
        images.get(&id).ok_or(CommandError::MissingImage(id))
    }

    /// Fails for an empty `source` or one that reaches past image `image`.
    pub(super) fn check_source(&self, image: u32, source: Area) -> Result<(), CommandError> {
        let source_image = Self::check_image(&self.images, image)?;

        if source.x < 0
            || source.y < 0
            || source.width == 0
            || source.height == 0
            || i64::from(source.x) + i64::from(source.width) > i64::from(source_image.width())
            || i64::from(source.y) + i64::from(source.height) > i64::from(source_image.height())
        {
            return Err(CommandError::SourceArea {
                image,
                x: source.x,
                y: source.y,
                width: source.width,
                height: source.height,
                image_width: source_image.width(),
                image_height: source_image.height(),
            });
        }

        Ok(())
    }
}
