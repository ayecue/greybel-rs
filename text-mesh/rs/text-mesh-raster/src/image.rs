/// Image with four RGBA bytes per pixel, rows from top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RgbaImage {
    /// The image as an 8-bit RGBA PNG file.
    #[must_use]
    pub fn png(&self) -> Vec<u8> {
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
