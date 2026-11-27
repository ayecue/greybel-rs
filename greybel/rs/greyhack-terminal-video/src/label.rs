use greyhack_terminal_text::RgbaImage;

/// Frame labels such as `#14 3.52 s`, drawn with a 5 × 7 pixel font.
pub(crate) struct Label;

impl Label {
    const BACKGROUND: [u8; 4] = [0, 0, 0, 200];
    const GLYPH_HEIGHT: u32 = 7;
    const GLYPH_WIDTH: u32 = 5;
    const PADDING: u32 = 4;
    const SCALE: u32 = 2;
    const TEXT: [u8; 4] = [235, 235, 235, 255];

    /// Rows of each glyph, top first; bit 4 is the leftmost pixel.
    fn find_rows(character: char) -> [u8; 7] {
        match character {
            '0' => [14, 17, 19, 21, 25, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [31, 2, 4, 2, 1, 17, 14],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 30, 1, 1, 17, 14],
            '6' => [6, 8, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 8, 8, 8],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 2, 12],
            '#' => [10, 10, 31, 10, 31, 10, 10],
            '.' => [0, 0, 0, 0, 0, 12, 12],
            's' => [0, 0, 14, 16, 14, 1, 30],
            _ => [0; 7],
        }
    }

    pub(crate) const fn height() -> u32 {
        Self::GLYPH_HEIGHT * Self::SCALE + 2 * Self::PADDING
    }

    /// Draws `text` on a dark box at the top left corner (`x`, `y`) of `image`.
    pub(crate) fn draw(image: &mut RgbaImage, x: u32, y: u32, text: &str) {
        let advance = (Self::GLYPH_WIDTH + 1) * Self::SCALE;
        let width = u32::try_from(text.chars().count()).unwrap_or(0) * advance + 2 * Self::PADDING;

        Self::fill(image, x, y, width, Self::height(), Self::BACKGROUND);

        for (index, character) in (0..).zip(text.chars()) {
            let left = x + Self::PADDING + index * advance;

            for (row, bits) in (0..).zip(Self::find_rows(character)) {
                for column in 0..Self::GLYPH_WIDTH {
                    if bits & (1 << (Self::GLYPH_WIDTH - 1 - column)) != 0 {
                        Self::fill(
                            image,
                            left + column * Self::SCALE,
                            y + Self::PADDING + row * Self::SCALE,
                            Self::SCALE,
                            Self::SCALE,
                            Self::TEXT,
                        );
                    }
                }
            }
        }
    }

    /// Blends `color` over the rectangle, clipped to the image.
    fn fill(image: &mut RgbaImage, x: u32, y: u32, width: u32, height: u32, color: [u8; 4]) {
        let alpha = u32::from(color[3]);

        for row in y..(y + height).min(image.height) {
            for column in x..(x + width).min(image.width) {
                let offset = ((row * image.width + column) * 4) as usize;

                for (target, &value) in image.rgba[offset..offset + 3].iter_mut().zip(&color) {
                    let blend =
                        (u32::from(value) * alpha + u32::from(*target) * (255 - alpha)) / 255;

                    *target = u8::try_from(blend).unwrap_or(u8::MAX);
                }

                image.rgba[offset + 3] = 255;
            }
        }
    }
}
