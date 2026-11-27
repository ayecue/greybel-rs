use greyhack_terminal_text::RgbaImage;

use crate::label::Label;

/// Frames side by side in one image, row by row, each with a label such as `#14 3.52 s`.
pub struct ContactSheet;

impl ContactSheet {
    const BACKGROUND: [u8; 4] = [16, 20, 24, 255];
    const COLUMN_LIMIT: usize = 4;
    const GAP: u32 = 8;
    const MAX_WIDTH: u32 = 1600;

    /// Composes `cells`, which all have the size of the first, scaled down to fit `MAX_WIDTH`.
    #[must_use]
    pub fn compose(cells: &[(String, RgbaImage)]) -> RgbaImage {
        let Some((_, first)) = cells.first() else {
            return RgbaImage {
                width: 1,
                height: 1,
                rgba: Self::BACKGROUND.to_vec(),
            };
        };
        let count = u32::try_from(cells.len()).unwrap_or(u32::MAX);
        let columns = Self::count_columns(cells.len());
        let rows = count.div_ceil(columns);
        let available = Self::MAX_WIDTH - Self::GAP * (columns + 1);
        let cell_width = first.width.min(available / columns).max(1);
        let cell_height = (u64::from(first.height) * u64::from(cell_width)
            / u64::from(first.width))
        .try_into()
        .unwrap_or(u32::MAX)
        .max(1);
        let width = columns * cell_width + Self::GAP * (columns + 1);
        let height = rows * cell_height + Self::GAP * (rows + 1);
        let mut sheet = RgbaImage {
            width,
            height,
            rgba: Self::BACKGROUND.repeat((width * height) as usize),
        };

        for (index, (label, image)) in (0..).zip(cells) {
            let left = Self::GAP + (index % columns) * (cell_width + Self::GAP);
            let top = Self::GAP + (index / columns) * (cell_height + Self::GAP);

            Self::resample_into(image, &mut sheet, left, top, cell_width, cell_height);
            Label::draw(&mut sheet, left, top, label);
        }

        sheet
    }

    fn count_columns(count: usize) -> u32 {
        let mut columns = 1;

        while columns * columns < count && columns < Self::COLUMN_LIMIT {
            columns += 1;
        }

        u32::try_from(columns).unwrap_or(1)
    }

    /// Copies `source` into the `width` × `height` area at (`left`, `top`), averaging the source pixels each target
    /// pixel covers.
    fn resample_into(
        source: &RgbaImage,
        target: &mut RgbaImage,
        left: u32,
        top: u32,
        width: u32,
        height: u32,
    ) {
        let span = |index: u32, size: u32, source_size: u32| {
            let scale = |index: u32| {
                u32::try_from(u64::from(index) * u64::from(source_size) / u64::from(size))
                    .unwrap_or(source_size)
            };
            let start = scale(index);

            start..scale(index + 1).max(start + 1).min(source_size)
        };

        for row in 0..height {
            let rows = span(row, height, source.height);

            for column in 0..width {
                let columns = span(column, width, source.width);
                let mut sums = [0u64; 4];
                let mut count = 0u64;

                for source_row in rows.clone() {
                    for source_column in columns.clone() {
                        let offset = ((source_row * source.width + source_column) * 4) as usize;

                        for (sum, &value) in sums.iter_mut().zip(&source.rgba[offset..offset + 4]) {
                            *sum += u64::from(value);
                        }

                        count += 1;
                    }
                }

                let offset = (((top + row) * target.width + left + column) * 4) as usize;

                for (channel, sum) in sums.iter().enumerate() {
                    target.rgba[offset + channel] =
                        u8::try_from(sum / count.max(1)).unwrap_or(u8::MAX);
                }
            }
        }
    }
}
