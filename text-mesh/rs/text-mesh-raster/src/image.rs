#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageTransform {
    pub region: Option<ImageRegion>,
    pub scale: u32,
}

impl Default for ImageTransform {
    fn default() -> Self {
        Self {
            region: None,
            scale: 1,
        }
    }
}

impl ImageTransform {
    pub const MAX_SCALE: u32 = 16;

    #[must_use]
    pub fn new(region: Option<ImageRegion>, scale: u32) -> Self {
        Self {
            region,
            scale: scale.clamp(1, Self::MAX_SCALE),
        }
    }

    #[must_use]
    pub fn apply(self, image: &RgbaImage) -> RgbaImage {
        let region = self.resolve_region(image);
        let width = region.width * self.scale;
        let height = region.height * self.scale;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for y in 0..height {
            let source_y = region.y + y / self.scale;

            for x in 0..width {
                let source_x = region.x + x / self.scale;
                let source = ((source_y * image.width + source_x) * 4) as usize;

                rgba.extend_from_slice(&image.rgba[source..source + 4]);
            }
        }

        RgbaImage {
            width,
            height,
            rgba,
        }
    }

    fn resolve_region(self, image: &RgbaImage) -> ImageRegion {
        let Some(region) = self.region else {
            return ImageRegion {
                x: 0,
                y: 0,
                width: image.width,
                height: image.height,
            };
        };
        let x = region.x.min(image.width.saturating_sub(1));
        let y = region.y.min(image.height.saturating_sub(1));

        ImageRegion {
            x,
            y,
            width: region.width.max(1).min(image.width - x),
            height: region.height.max(1).min(image.height - y),
        }
    }
}

impl RgbaImage {
    pub fn decode_png(png: &[u8]) -> Result<Self, png::DecodingError> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png));

        decoder.set_transformations(png::Transformations::normalize_to_color8());

        let mut reader = decoder.read_info()?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .expect("the decoded PNG has a buffer size")
        ];
        let info = reader.next_frame(&mut buffer)?;
        let data = &buffer[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => data.to_vec(),
            png::ColorType::Rgb => data
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], u8::MAX])
                .collect(),
            png::ColorType::Grayscale => data
                .iter()
                .flat_map(|&value| [value, value, value, u8::MAX])
                .collect(),
            png::ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
                .collect(),
            png::ColorType::Indexed => {
                unreachable!("the PNG decoder expands indexed pixels")
            }
        };

        Ok(Self {
            width: info.width,
            height: info.height,
            rgba,
        })
    }

    #[must_use]
    pub fn encode_png(&self) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.width, self.height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);

        let mut writer = encoder
            .write_header()
            .expect("a PNG header writes to memory");

        writer
            .write_image_data(&self.rgba)
            .expect("the RGBA rows match the image size");
        writer.finish().expect("a PNG writes to memory");

        file
    }
}
