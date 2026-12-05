use greybel_io::{Output, TextScreen};
use greybel_scene_render::SceneRender;
use greyhack_terminal_text::{TerminalImage, TerminalView};
use greyhack_text_mesh_assets::{AtlasFile, TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_core::LineSplitRule;
use text_mesh_webgl::{MeshMaterial, Projection, SamplePattern, SdfUniforms};
use typedef_core::Bytes;

use crate::protocol::terminal::{
    Atlas, CanvasPlacement, CanvasRegion, Color, DistanceField, Frame, Image, Material, Mesh,
    Scene, TextureFailure, TextureSet, Vector2, Vector4, Viewport,
};

#[derive(Debug, Clone)]
pub struct Terminal {
    screen: TextScreen,
    view: TerminalView,
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    #[must_use]
    pub fn new() -> Self {
        Self {
            screen: TextScreen::default(),
            view: TerminalView::new(1.0, 1.0),
        }
    }

    #[must_use]
    pub const fn view(&self) -> &TerminalView {
        &self.view
    }

    pub fn show(&mut self, output: &[Output]) -> String {
        let was_locked = self.screen.is_scroll_lock_active();

        self.screen.apply(output);

        let is_locked = self.screen.is_scroll_lock_active();

        if is_locked {
            self.view.set_follow(false);
        } else if was_locked {
            self.view.set_follow(true);
        }

        let text = self.screen.text();

        self.view.set_text(&text);

        text
    }

    pub fn set_split_rule(&mut self, split_rule: LineSplitRule) {
        self.view.set_split_rule(split_rule);
        self.view.set_text(&self.screen.text());
    }

    pub fn scroll_by(&mut self, delta: f32) {
        self.view.scroll_by(delta);
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Viewport dimensions are clamped positive and converted to whole physical pixels"
    )]
    pub fn draw(&mut self, viewport: &Viewport) -> Scene {
        let (width, height) = (viewport.width.max(1.0), viewport.height.max(1.0));
        let region = self
            .screen
            .scene_layer()
            .region_frame()
            .region_for(width, height);

        self.view.resize_region(width, height, &region);

        let projection = Projection {
            width,
            height,
            pixel_ratio: viewport.pixel_ratio,
        };
        let [screen_width, screen_height] = projection.screen();
        let background = TERMINAL_THEME.background;
        let frame = Frame {
            width: screen_width.max(1.0) as u32,
            height: screen_height.max(1.0) as u32,
            projection: projection.matrix().to_vec(),
            samples: SamplePattern::offsets(TerminalView::SAMPLE_COUNT)
                .iter()
                .map(|&[x, y]| Vector2 {
                    x: x * viewport.pixel_ratio,
                    y: -y * viewport.pixel_ratio,
                })
                .collect(),
            anisotropy: TerminalView::ANISOTROPY,
            background: Color {
                r: background.r,
                g: background.g,
                b: background.b,
                a: background.a,
            },
        };
        let meshes = self
            .view
            .meshes()
            .into_iter()
            .filter(|mesh| mesh.vertex_count() > 0)
            .map(|mesh| Mesh {
                material: Self::convert_material(mesh.material),
                vertices: Bytes(mesh.vertex_data()),
            })
            .collect();

        Scene {
            frame,
            meshes,
            placements: self.convert_placements(),
            region: Some(CanvasRegion {
                y: region.y,
                width: region.width,
                height: region.height,
                text_y: region.text_y,
                text_height: region.text_height,
            }),
        }
    }

    /// The scene's frame as the canvas region's one placement, at the nearest UI pixel: the terminal protocol's
    /// placements have integer positions.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a scene's position is within ±65,536 UI pixels"
    )]
    fn convert_placements(&self) -> Vec<CanvasPlacement> {
        let Some(frame) = self.screen.scene_layer().region_frame().scene else {
            return Vec::new();
        };
        let pixels = SceneRender::pixels(&frame);
        let mut rgba = Vec::with_capacity(pixels.len() * 4);

        for color in pixels.iter() {
            rgba.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }

        vec![CanvasPlacement {
            id: 1,
            version: frame.version,
            x: frame.area.x.round() as i32,
            y: frame.area.y.round() as i32,
            width: frame.area.width,
            height: frame.area.height,
            scale: frame.scale,
            rgba: Bytes(rgba),
        }]
    }

    pub fn paint(&mut self, viewport: &Viewport) -> Image {
        let (width, height) = (viewport.width.max(1.0), viewport.height.max(1.0));
        let region_frame = self.screen.scene_layer().region_frame();
        let region = region_frame.region_for(width, height);

        self.view.resize_region(width, height, &region);

        let mut image = TerminalImage::draw(&self.view, viewport.pixel_ratio);

        SceneRender::compose(
            &region_frame,
            &mut image.rgba,
            image.width,
            image.height,
            viewport.pixel_ratio,
        );

        Image {
            width: image.width,
            height: image.height,
            rgba: Bytes(image.rgba),
            placements: self.convert_placements(),
            region: Some(CanvasRegion {
                y: region.y,
                width: region.width,
                height: region.height,
                text_y: region.text_y,
                text_height: region.text_height,
            }),
        }
    }

    pub fn load_textures() -> Result<TextureSet, TextureFailure> {
        let mut atlases = Vec::new();

        for (font, asset) in TERMINAL_TEXT.font_set.fonts.iter().enumerate() {
            for index in 0..asset.atlas.map_or(0, |atlas| atlas.count) {
                let file = AtlasFile::find(&asset.name, index).ok_or_else(|| {
                    TextureFailure::MissingAtlas {
                        font: asset.name.to_string(),
                        index,
                    }
                })?;

                atlases.push(Atlas {
                    font: u32::try_from(font).expect("the font index fits u32"),
                    index,
                    width: u32::from(file.width),
                    height: u32::from(file.height),
                    alpha: Bytes::from(file.alpha),
                });
            }
        }

        let sheet = TERMINAL_TEXT.sprite_sheet;

        Ok(TextureSet {
            atlases,
            sprite_sheet: Image {
                width: u32::from(sheet.width),
                height: u32::from(sheet.height),
                rgba: Bytes::from(sheet.rgba),
                placements: Vec::new(),
                region: None,
            },
        })
    }

    fn convert_material(material: MeshMaterial) -> Material {
        let Some((font, atlas)) = material.font() else {
            return Material::Sprites;
        };

        Material::Font {
            font: u32::try_from(font).expect("the font index fits u32"),
            atlas,
            uniforms: SdfUniforms::from_mesh_material(&TERMINAL_TEXT.font_set, material).map(
                |uniforms| {
                    let vector2 = |[x, y]: [f32; 2]| Vector2 { x, y };
                    let vector4 = |[x, y, z, w]: [f32; 4]| Vector4 { x, y, z, w };

                    DistanceField {
                        face_color: vector4(uniforms.face_color),
                        outline_color: vector4(uniforms.outline_color),
                        gradient_scale: uniforms.gradient_scale,
                        sharpness: uniforms.sharpness,
                        weight_normal: uniforms.weight_normal,
                        weight_bold: uniforms.weight_bold,
                        face_dilate: uniforms.face_dilate,
                        scale_ratio_a: uniforms.scale_ratio_a,
                        outline_width: uniforms.outline_width,
                        outline_softness: uniforms.outline_softness,
                        scale: vector2(uniforms.scale),
                        vertex_offset: vector2(uniforms.vertex_offset),
                    }
                },
            ),
        }
    }
}
