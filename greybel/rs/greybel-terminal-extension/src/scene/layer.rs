mod images;
mod level;
mod limits;
mod objects;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use super::image::SceneImage;
use super::shaded_palette::ShadedPalette;
use crate::{
    Command, CommandError, DockSide, FrameImage, FrameObject, LevelSettings, RegionFrame, Rgba,
    SceneCamera, SceneFrame, SceneKind, SceneObject, SceneRectangle, TerminalSize,
};

/// A terminal's images and scene, changed by its commands; `Show` makes the scene's state its visible
/// [`SceneFrame`]. The message hook's `SceneLayer` applies the same commands with the same limits and failures.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneLayer {
    palette: ShadedPalette,
    images: BTreeMap<u32, SceneImage>,
    scene: Option<SceneState>,
    dock: DockSide,
    frame: Option<Arc<SceneFrame>>,
    show_count: u64,
    /// A command changed images, the palette or the scene since the last `Show`.
    is_changed: bool,
}

/// What a scene was created or last moved with, and its camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneSettings {
    pub kind: SceneKind,
    pub area: SceneRectangle,
    /// UI pixels per scene pixel.
    pub scale: f64,
    pub background: Rgba,
    pub camera: SceneCamera,
}

#[derive(Debug, Clone, PartialEq)]
struct SceneState {
    kind: SceneKind,
    area: SceneRectangle,
    scale: f64,
    background: Rgba,
    camera: SceneCamera,
    level: LevelSettings,
    objects: BTreeMap<u32, Arc<SceneObject>>,
    triangle_count: u64,
    /// Bytes of the objects' tiles.
    object_memory: usize,
}

impl Default for SceneLayer {
    fn default() -> Self {
        Self {
            palette: ShadedPalette::new(Vec::new()),
            images: BTreeMap::new(),
            scene: None,
            dock: DockSide::Top,
            frame: None,
            show_count: 0,
            is_changed: false,
        }
    }
}

impl SceneLayer {
    #[must_use]
    pub const fn has_scene(&self) -> bool {
        self.scene.is_some()
    }

    pub fn apply(&mut self, command: &Command) -> Result<(), CommandError> {
        if let Some(kinds) = Self::find_kinds(command) {
            let scene = self.scene.as_ref().ok_or(CommandError::MissingScene)?.kind;

            if !kinds.contains(&scene) {
                return Err(CommandError::SceneKind {
                    command: command.name(),
                    kinds,
                    scene,
                });
            }
        }

        self.apply_command(command)?;

        if command.is_drawing() && !matches!(command, Command::Show) {
            self.is_changed = true;
        }

        Ok(())
    }

    /// The scene kinds that take a command; `None` for the commands of every kind and those without a scene.
    const fn find_kinds(command: &Command) -> Option<&'static [SceneKind]> {
        match command {
            Command::Camera { .. } => Some(&[SceneKind::Flat]),
            Command::Fade { .. }
            | Command::Flash { .. }
            | Command::LevelCamera { .. }
            | Command::Wall { .. }
            | Command::Plane { .. }
            | Command::Billboard { .. }
            | Command::Background { .. }
            | Command::Light { .. }
            | Command::LevelPlaceBatch { .. } => Some(&[SceneKind::Level, SceneKind::Space]),
            Command::Mesh { .. } | Command::SpacePlaceBatch { .. } => Some(&[SceneKind::Space]),
            _ => None,
        }
    }

    fn apply_command(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Dock { side } => {
                self.dock = *side;

                Ok(())
            }
            Command::Palette { .. }
            | Command::Image { .. }
            | Command::Frame { .. }
            | Command::Patch { .. }
            | Command::Fill { .. }
            | Command::Blit { .. }
            | Command::ColumnBatch { .. }
            | Command::SpanBatch { .. }
            | Command::LineBatch { .. }
            | Command::DestroyImage { .. }
            | Command::Pivot { .. } => self.apply_image(command),
            Command::Scene { .. }
            | Command::SceneArea { .. }
            | Command::Camera { .. }
            | Command::Show
            | Command::DestroyScene => self.apply_scene(command),
            Command::Fade { .. }
            | Command::Flash { .. }
            | Command::LevelCamera { .. }
            | Command::Wall { .. }
            | Command::Plane { .. }
            | Command::Billboard { .. }
            | Command::Background { .. }
            | Command::Light { .. }
            | Command::LevelPlaceBatch { .. }
            | Command::Mesh { .. }
            | Command::SpacePlaceBatch { .. } => self.apply_level(command),
            Command::Sprite { .. }
            | Command::Rectangle { .. }
            | Command::Circle { .. }
            | Command::Polygon { .. }
            | Command::Segment { .. }
            | Command::Text { .. }
            | Command::Tilemap { .. } => {
                self.find_scene()?;

                match self.create_object(command)? {
                    Some((id, object)) => self.add_object(id, object),
                    None => Ok(()),
                }
            }
            _ => self.apply_change(command),
        }
    }

    fn apply_scene(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Scene {
                kind,
                area,
                scale,
                background,
            } => self.create_scene(*kind, *area, *scale, *background),
            Command::SceneArea { area, scale } => self.place_scene(*area, *scale),
            Command::Camera { x, y, zoom } => {
                Self::check_position(*x)?;
                Self::check_position(*y)?;
                Self::check_scale(*zoom)?;
                self.find_scene()?.camera = SceneCamera {
                    x: *x,
                    y: *y,
                    zoom: *zoom,
                };

                Ok(())
            }
            Command::Show => self.show(),
            Command::DestroyScene => {
                self.scene.take().ok_or(CommandError::MissingScene)?;
                self.frame = None;

                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    #[must_use]
    pub const fn dock(&self) -> DockSide {
        self.dock
    }

    /// Bytes of the images, the scene's pixels and the objects' tiles, as [`Self::MEMORY_LIMIT`] counts them.
    #[must_use]
    pub fn memory(&self) -> usize {
        self.images.values().map(SceneImage::memory).sum::<usize>()
            + self.scene.as_ref().map_or(0, |scene| {
                Self::scene_memory(scene.area) + scene.object_memory
            })
    }

    #[must_use]
    pub fn scene(&self) -> Option<SceneSettings> {
        self.scene.as_ref().map(|scene| SceneSettings {
            kind: scene.kind,
            area: scene.area,
            scale: scene.scale,
            background: scene.background,
            camera: scene.camera,
        })
    }

    /// The triangles of the scene's objects, as the limit counts them.
    #[must_use]
    pub fn triangle_count(&self) -> u64 {
        self.scene.as_ref().map_or(0, |scene| scene.triangle_count)
    }

    /// The camera, fade and flash of the scene.
    #[must_use]
    pub fn level(&self) -> Option<LevelSettings> {
        self.scene.as_ref().map(|scene| scene.level)
    }

    /// The scene's objects by id.
    pub fn objects(&self) -> impl Iterator<Item = (u32, &SceneObject)> + '_ {
        self.scene
            .iter()
            .flat_map(|scene| scene.objects.iter().map(|(&id, object)| (id, &**object)))
    }

    /// What the canvas region shows.
    #[must_use]
    pub fn region_frame(&self) -> RegionFrame {
        RegionFrame {
            dock: self.dock,
            scene: self.frame.clone(),
        }
    }

    #[must_use]
    pub fn text_size(&self, window: TerminalSize) -> TerminalSize {
        self.region_frame().region(window).text_size()
    }

    fn create_scene(
        &mut self,
        kind: SceneKind,
        area: SceneRectangle,
        scale: f64,
        background: u32,
    ) -> Result<(), CommandError> {
        if self.scene.is_some() {
            return Err(CommandError::SceneExists);
        }

        Self::check_scene_area(area, scale)?;
        self.check_memory(Self::scene_memory(area), 0)?;
        self.scene = Some(SceneState {
            kind,
            area,
            scale,
            background: Rgba {
                a: u8::MAX,
                ..Rgba::from_rgba(background)
            },
            camera: SceneCamera {
                x: Self::center(area.width),
                y: Self::center(area.height),
                zoom: 1.0,
            },
            level: LevelSettings::DEFAULT,
            objects: BTreeMap::new(),
            triangle_count: 0,
            object_memory: 0,
        });

        Ok(())
    }

    fn place_scene(&mut self, area: SceneRectangle, scale: f64) -> Result<(), CommandError> {
        let previous =
            Self::scene_memory(self.scene.as_ref().ok_or(CommandError::MissingScene)?.area);

        Self::check_scene_area(area, scale)?;
        self.check_memory(Self::scene_memory(area), previous)?;

        let scene = self.find_scene()?;

        scene.area = area;
        scene.scale = scale;

        Ok(())
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "a scale is 1/256 to 16, drawn in f32"
    )]
    fn show(&mut self) -> Result<(), CommandError> {
        let scene = self.scene.as_ref().ok_or(CommandError::MissingScene)?;

        if !self.is_changed && self.frame.is_some() {
            return Ok(());
        }

        let mut objects: Vec<FrameObject> = scene
            .objects
            .iter()
            .filter(|(_, object)| object.is_visible)
            .map(|(&id, object)| FrameObject {
                id,
                object: Arc::clone(object),
            })
            .collect();

        objects.sort_by_key(|entry| (entry.object.order, entry.id));

        let mut images = BTreeMap::new();

        for entry in &objects {
            if let Some(id) = entry.object.image()
                && !images.contains_key(&id)
                && let Some(image) = self.images.get_mut(&id)
            {
                images.insert(
                    id,
                    FrameImage {
                        width: image.width(),
                        height: image.height(),
                        pivot: image.pivot(),
                        colors: image.resolve(&self.palette),
                    },
                );
            }
        }

        self.show_count += 1;
        self.is_changed = false;
        self.frame = Some(Arc::new(SceneFrame {
            version: self.show_count,
            kind: scene.kind,
            area: scene.area,
            scale: scene.scale as f32,
            background: scene.background,
            camera: scene.camera,
            level: scene.level,
            objects,
            images,
            pixels: OnceLock::new(),
        }));

        Ok(())
    }

    fn find_scene(&mut self) -> Result<&mut SceneState, CommandError> {
        self.scene.as_mut().ok_or(CommandError::MissingScene)
    }

    /// Half of `size` scene pixels.
    fn center(size: u32) -> f64 {
        f64::from(size) / 2.0
    }
}
