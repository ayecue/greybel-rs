use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::{Point, Rgba, SceneKind, SceneObject, SceneRectangle};

#[derive(Debug)]
pub struct SceneFrame {
    pub version: u64,
    pub kind: SceneKind,
    pub area: SceneRectangle,
    /// UI pixels per scene pixel.
    pub scale: f32,
    pub background: Rgba,
    pub camera: SceneCamera,
    pub level: LevelSettings,
    pub objects: Vec<FrameObject>,
    pub images: BTreeMap<u32, FrameImage>,
    pub(crate) pixels: OnceLock<Arc<[Rgba]>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameObject {
    pub id: u32,
    pub object: Arc<SceneObject>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    /// Pixels from the image's top left.
    pub pivot: Option<Point>,
    pub colors: Arc<[Rgba]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCamera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelSettings {
    pub camera: LevelCamera,
    /// World units; 0 without a fade.
    pub fade_distance: f64,
    pub fade_level: u8,
    pub flash: Rgba,
}

/// The eye of a `Level` scene: at `x`, `y`, `z` (world units) facing `angle` and looking `pitch` up, seeing
/// `field_of_view` across the scene's width (all in degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    pub pitch: f64,
    pub field_of_view: f64,
    /// Scene pixels the picture moves down, an off-centre projection that doesn't turn the camera.
    pub shift: f64,
}

impl LevelSettings {
    pub const DEFAULT: Self = Self {
        camera: LevelCamera {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            angle: 0.0,
            pitch: 0.0,
            field_of_view: 90.0,
            shift: 0.0,
        },
        fade_distance: 0.0,
        fade_level: 0,
        flash: Rgba::TRANSPARENT,
    };
}

impl SceneFrame {
    pub fn pixels(&self, render: impl FnOnce(&Self) -> Vec<Rgba>) -> Arc<[Rgba]> {
        Arc::clone(self.pixels.get_or_init(|| Arc::from(render(self))))
    }
}

/// The drawn pixels follow from the other fields.
impl PartialEq for SceneFrame {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version
            && self.kind == other.kind
            && self.area == other.area
            && self.scale.to_bits() == other.scale.to_bits()
            && self.background == other.background
            && self.camera == other.camera
            && self.level == other.level
            && self.objects == other.objects
            && self.images == other.images
    }
}
