use std::sync::LazyLock;

use greyhack_text_mesh_assets::{AtlasFile, TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_raster::{RasterFrame, Rasterizer, RgbaImage, Texture, TextureTable};
use text_mesh_webgl::Projection;

use crate::view::TerminalView;

static TEXTURES: LazyLock<TextureTable<'static>> = LazyLock::new(|| {
    let mut textures = TextureTable::default();

    for (font, asset) in TERMINAL_TEXT.font_set.fonts.iter().enumerate() {
        for index in 0..asset.atlas.map_or(0, |atlas| atlas.count) {
            if let Some(file) = AtlasFile::find(&asset.name, index) {
                textures.set_atlas(
                    font,
                    index,
                    Texture {
                        width: u32::from(file.width),
                        height: u32::from(file.height),
                        pixels: file.alpha,
                    },
                );
            }
        }
    }

    let sheet = TERMINAL_TEXT.sprite_sheet;

    textures.set_sprite_sheet(Texture {
        width: u32::from(sheet.width),
        height: u32::from(sheet.height),
        pixels: sheet.rgba,
    });

    textures
});

pub struct TerminalImage;

impl TerminalImage {
    #[must_use]
    pub fn draw(view: &TerminalView, pixel_ratio: f32) -> RgbaImage {
        let frame = RasterFrame {
            projection: Projection {
                width: view.width(),
                height: view.height(),
                pixel_ratio,
            },
            sample_count: TerminalView::SAMPLE_COUNT,
            anisotropy: TerminalView::ANISOTROPY,
            background: TERMINAL_THEME.background,
        };

        Rasterizer::new(&TERMINAL_TEXT.font_set, &TEXTURES).draw(&frame, &view.meshes())
    }
}
