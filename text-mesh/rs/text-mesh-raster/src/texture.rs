use std::collections::HashMap;

/// Texture pixels, rows from top to bottom: one byte per pixel for a font atlas, four (RGBA) for a sprite sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Texture<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
}

impl Texture<'_> {
    /// Bilinear sample at Unity UV `uv` (v from the bottom row up), clamped to the edges, as WebGL's `LINEAR`
    /// filtering of the texture uploaded with `UNPACK_FLIP_Y_WEBGL`. Returns `channels` values from 0 to 1.
    pub(crate) fn sample<const CHANNELS: usize>(&self, uv: [f32; 2]) -> [f32; CHANNELS] {
        let x = uv[0] * self.width as f32 - 0.5;
        let y = uv[1] * self.height as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let column = |x: f32| x.clamp(0.0, self.width as f32 - 1.0) as usize;
        let row =
            |y: f32| self.height as usize - 1 - y.clamp(0.0, self.height as f32 - 1.0) as usize;
        let (left, right) = (column(x0), column(x0 + 1.0));
        let (bottom, top) = (row(y0), row(y0 + 1.0));
        let texel = |row: usize, column: usize, channel: usize| {
            f32::from(self.pixels[(row * self.width as usize + column) * CHANNELS + channel])
                / 255.0
        };

        std::array::from_fn(|channel| {
            let lower =
                texel(bottom, left, channel) * (1.0 - fx) + texel(bottom, right, channel) * fx;
            let upper = texel(top, left, channel) * (1.0 - fx) + texel(top, right, channel) * fx;

            lower * (1.0 - fy) + upper * fy
        })
    }
}

/// The font atlases and the sprite sheet meshes sample.
#[derive(Debug, Clone, Default)]
pub struct TextureTable<'a> {
    atlases: HashMap<(usize, u8), Texture<'a>>,
    sprite_sheet: Option<Texture<'a>>,
}

impl<'a> TextureTable<'a> {
    pub fn set_atlas(&mut self, font: usize, index: u8, texture: Texture<'a>) {
        self.atlases.insert((font, index), texture);
    }

    pub fn set_sprite_sheet(&mut self, texture: Texture<'a>) {
        self.sprite_sheet = Some(texture);
    }

    pub(crate) fn atlas(&self, font: usize, index: u8) -> Option<&Texture<'a>> {
        self.atlases.get(&(font, index))
    }

    pub(crate) const fn sprite_sheet(&self) -> Option<&Texture<'a>> {
        self.sprite_sheet.as_ref()
    }
}
