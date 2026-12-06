use super::{SceneModel, SceneState};
use crate::scene::image::SceneImage;
use crate::{
    BlendPixel, Command, DockSide, FrameImage, LevelSettings, Point, Rgba, SceneCamera, SceneFrame,
    SceneKind, SceneRectangle,
};

/// The scene settings a frame or the current scene has.
#[derive(Clone, Copy, PartialEq)]
struct SceneView {
    kind: SceneKind,
    area: SceneRectangle,
    scale: f64,
    background: Rgba,
    camera: SceneCamera,
    level: LevelSettings,
}

impl SceneModel {
    /// Commands that recreate this model on a new one: the palette, the images, the dock and the scene with its
    /// objects, then a `Show` when it has a shown frame. With changes after that frame, the commands first recreate
    /// and show the frame, then make the changes, so the new model shows the same frame and has the same scene.
    #[must_use]
    pub fn to_commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();

        match (&self.scene, &self.frame) {
            (Some(scene), Some(frame)) if self.is_dirty => {
                Self::write_frame(frame, &mut commands);

                for object in &frame.objects {
                    commands.push(Command::DestroyObject { object: object.id });
                }

                for &id in frame.images.keys() {
                    if !self.images.contains_key(&id) {
                        commands.push(Command::DestroyImage { image: id });
                    }
                }

                self.write_images(&mut commands);
                self.write_dock(&mut commands);
                SceneView::from_frame(frame)
                    .write_changes(&SceneView::from_scene(scene), &mut commands);
                scene.write_objects(&mut commands);
            }
            (scene, frame) => {
                self.write_images(&mut commands);
                self.write_dock(&mut commands);

                if let Some(scene) = scene {
                    SceneView::from_scene(scene).write_creation(&mut commands);
                    scene.write_objects(&mut commands);

                    if frame.is_some() {
                        commands.push(Command::Show);
                    }
                }
            }
        }

        commands
    }

    fn write_images(&self, commands: &mut Vec<Command>) {
        let colors: Vec<u32> = self
            .palette
            .colors()
            .iter()
            .map(|color| color.to_rgba())
            .collect();
        let need = self
            .images
            .values()
            .map(SceneImage::palette_need)
            .max()
            .unwrap_or_default();

        // Uploads check their indices against the palette, which can be shorter than those of earlier uploads.
        if need > colors.len() {
            let mut upload_colors = colors.clone();

            upload_colors.resize(need, 0);
            commands.push(Command::Palette {
                colors: upload_colors,
            });
        } else if !colors.is_empty() {
            commands.push(Command::Palette {
                colors: colors.clone(),
            });
        }

        for (&id, image) in &self.images {
            commands.extend(image.to_commands(id));
        }

        if need > colors.len() {
            commands.push(Command::Palette { colors });
        }
    }

    fn write_dock(&self, commands: &mut Vec<Command>) {
        if self.dock != DockSide::Top {
            commands.push(Command::Dock { side: self.dock });
        }
    }

    /// Commands that create and show `frame`: its images as their shown colors, a palette of their transparent
    /// colors indexing the transparent pixels and blends coloring the others, then its scene and objects.
    fn write_frame(frame: &SceneFrame, commands: &mut Vec<Command>) {
        let mut transparent_colors: Vec<u32> = Vec::new();
        let mut uploads = Vec::new();

        for (&id, image) in &frame.images {
            uploads.push(Self::create_frame_image(id, image, &mut transparent_colors));
        }

        if transparent_colors.is_empty() {
            transparent_colors.push(Rgba::TRANSPARENT.to_rgba());
        }

        commands.push(Command::Palette {
            colors: transparent_colors,
        });
        commands.extend(uploads);
        SceneView::from_frame(frame).write_creation(commands);

        for object in &frame.objects {
            commands.extend(object.object.to_commands(object.id));
        }

        commands.push(Command::Show);
    }

    fn create_frame_image(
        id: u32,
        image: &FrameImage,
        transparent_colors: &mut Vec<u32>,
    ) -> Command {
        let mut pixels = Vec::with_capacity(image.colors.len());
        let mut blends = Vec::new();

        for (pixel, color) in image.colors.iter().enumerate() {
            if color.a == 0 {
                let rgba = color.to_rgba();
                let index = match transparent_colors.iter().position(|&entry| entry == rgba) {
                    Some(index) => index,
                    None if transparent_colors.len() < Self::PALETTE_LIMIT => {
                        transparent_colors.push(rgba);

                        transparent_colors.len() - 1
                    }
                    None => 0,
                };

                pixels.push(u16::try_from(index).expect("a palette has at most 4096 colors"));
            } else {
                pixels.push(0);
                blends.push(BlendPixel {
                    pixel: u32::try_from(pixel).expect("an image has at most 1024 × 1024 pixels"),
                    color: color.to_rgba(),
                });
            }
        }

        Command::ShadedImage {
            image: id,
            width: image.width,
            height: image.height,
            has_pivot: image.pivot.is_some(),
            pivot: image.pivot.unwrap_or(Point { x: 0.0, y: 0.0 }),
            is_wide: false,
            pixels,
            shades: Vec::new(),
            blends,
        }
    }
}

impl SceneState {
    fn write_objects(&self, commands: &mut Vec<Command>) {
        for (&id, object) in &self.objects {
            commands.extend(object.to_commands(id));
        }
    }
}

impl SceneView {
    const fn from_scene(scene: &SceneState) -> Self {
        Self {
            kind: scene.kind,
            area: scene.area,
            scale: scene.scale,
            background: scene.background,
            camera: scene.camera,
            level: scene.level,
        }
    }

    fn from_frame(frame: &SceneFrame) -> Self {
        Self {
            kind: frame.kind,
            area: frame.area,
            scale: f64::from(frame.scale),
            background: frame.background,
            camera: frame.camera,
            level: frame.level,
        }
    }

    /// A `Scene` command and the settings that differ from a new scene's.
    fn write_creation(&self, commands: &mut Vec<Command>) {
        commands.push(Command::Scene {
            kind: self.kind,
            area: self.area,
            scale: self.scale,
            background: self.background.to_rgba(),
        });

        let initial = Self {
            camera: SceneCamera {
                x: SceneModel::compute_center(self.area.width),
                y: SceneModel::compute_center(self.area.height),
                zoom: 1.0,
            },
            level: LevelSettings::DEFAULT,
            ..*self
        };

        initial.write_settings(self, commands);
    }

    /// Commands that change this scene, of the same kind and background, into `target`.
    fn write_changes(&self, target: &Self, commands: &mut Vec<Command>) {
        if self.area != target.area || self.scale.to_bits() != target.scale.to_bits() {
            commands.push(Command::SceneArea {
                area: target.area,
                scale: target.scale,
            });
        }

        self.write_settings(target, commands);
    }

    fn write_settings(&self, target: &Self, commands: &mut Vec<Command>) {
        let camera = target.camera;

        if camera != self.camera {
            commands.push(Command::Camera {
                x: camera.x,
                y: camera.y,
                zoom: camera.zoom,
            });
        }

        let level = target.level;
        let view = level.camera;

        if view != self.level.camera {
            commands.push(Command::LevelCamera {
                x: view.x,
                y: view.y,
                z: view.z,
                angle: view.angle,
                pitch: view.pitch,
                field_of_view: view.field_of_view,
                shift: view.shift,
            });
        }

        if (level.fade_distance, level.fade_level)
            != (self.level.fade_distance, self.level.fade_level)
        {
            commands.push(Command::Fade {
                distance: level.fade_distance,
                level: level.fade_level,
            });
        }

        if level.flash != self.level.flash {
            commands.push(Command::Flash {
                color: level.flash.to_rgba(),
            });
        }
    }
}
