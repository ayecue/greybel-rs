use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::{LevelSettings, Point, Rgba, SceneKind, SceneObject, SceneRectangle};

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
    /// Image pixel offset from its top-left corner.
    pub pivot: Option<Point>,
    pub colors: Arc<[Rgba]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCamera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl SceneFrame {
    pub fn pixels(&self, render: impl FnOnce(&Self) -> Vec<Rgba>) -> Arc<[Rgba]> {
        Arc::clone(self.pixels.get_or_init(|| Arc::from(render(self))))
    }
}

/// The cached pixel buffer is derived from the compared fields.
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
