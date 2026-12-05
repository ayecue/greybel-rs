use std::path::PathBuf;

use greyhack_terminal_text::RgbaImage;
use greyhack_test_support_client::protocol::test_support::WindowImageReply;

/// A Terminal window's capture: saved for the report and compared by its text area and canvas region.
pub struct WindowImage;

impl WindowImage {
    /// The folder `GREYBEL_WINDOW_IMAGES` names, where `save` writes the captures; none without it.
    fn find_folder() -> Option<PathBuf> {
        let folder = PathBuf::from(std::env::var_os("GREYBEL_WINDOW_IMAGES")?);

        std::fs::create_dir_all(&folder).expect("the image folder");

        Some(folder)
    }

    pub fn save(name: &str, reply: &WindowImageReply) {
        if let Some(folder) = Self::find_folder() {
            std::fs::write(folder.join(format!("{name}.png")), &reply.png.0).expect("written");
        }
    }

    /// The pixels of the window's text area and canvas region, row by row.
    pub fn read_content(reply: &WindowImageReply) -> Vec<[u8; 4]> {
        let image = RgbaImage::decode_png(&reply.png.0).expect("a PNG");
        let area = &reply.content;

        (area.y..area.y + area.height)
            .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let offset = ((y * image.width + x) * 4) as usize;

                [
                    image.rgba[offset],
                    image.rgba[offset + 1],
                    image.rgba[offset + 2],
                    image.rgba[offset + 3],
                ]
            })
            .collect()
    }

    /// The pixel `right` pixels left of the image's right edge and `top` below its top edge, or above its bottom edge
    /// for a negative `top`.
    pub fn read_edge_pixel(reply: &WindowImageReply, right: u32, top: i32) -> [u8; 4] {
        let image = RgbaImage::decode_png(&reply.png.0).expect("a PNG");
        let x = image.width - 1 - right;
        let y = if top >= 0 {
            top.unsigned_abs()
        } else {
            image.height - top.unsigned_abs()
        };
        let offset = ((y * image.width + x) * 4) as usize;

        [
            image.rgba[offset],
            image.rgba[offset + 1],
            image.rgba[offset + 2],
            image.rgba[offset + 3],
        ]
    }

    /// The pixels of the content areas that differ. Grey Hack blinks a block cursor while a program runs, which
    /// differs by up to one character cell.
    pub fn count_differences(reply: &WindowImageReply, reference: &WindowImageReply) -> usize {
        Self::read_content(reply)
            .iter()
            .zip(Self::read_content(reference))
            .filter(|(pixel, reference_pixel)| **pixel != *reference_pixel)
            .count()
    }
}
