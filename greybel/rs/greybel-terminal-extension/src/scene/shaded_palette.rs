use std::sync::OnceLock;

use crate::{CommandError, Rgba};

/// The palette's colors multiplied by each shade, as [`Rgba::darken`] does, built per shade on its first use, so
/// resolving a pixel is a table read. At most 255 × 4096 colors.
#[derive(Debug, Clone)]
pub(crate) struct ShadedPalette {
    colors: Vec<Rgba>,
    /// By shade 0 to 254; shade 255 is `colors`.
    rows: Box<[OnceLock<Box<[Rgba]>>]>,
}

impl ShadedPalette {
    pub(crate) fn new(colors: Vec<Rgba>) -> Self {
        Self {
            colors,
            rows: (0..u8::MAX).map(|_| OnceLock::new()).collect(),
        }
    }

    pub(crate) fn colors(&self) -> &[Rgba] {
        &self.colors
    }

    pub(crate) fn row(&self, shade: u8) -> &[Rgba] {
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

    pub(crate) fn find_color(&self, index: u16) -> Result<Rgba, CommandError> {
        self.colors
            .get(usize::from(index))
            .copied()
            .ok_or(CommandError::Color {
                color: index,
                palette_len: self.colors.len(),
            })
    }

    /// Fails for a pixel count other than `count` or an index outside the palette.
    pub(crate) fn check_pixels(&self, pixels: &[u16], count: usize) -> Result<(), CommandError> {
        if pixels.len() != count {
            return Err(CommandError::PixelCount {
                target: count,
                actual: pixels.len(),
            });
        }

        for &index in pixels {
            self.find_color(index)?;
        }

        Ok(())
    }
}

/// The cached rows follow from the colors.
impl PartialEq for ShadedPalette {
    fn eq(&self, other: &Self) -> bool {
        self.colors == other.colors
    }
}
