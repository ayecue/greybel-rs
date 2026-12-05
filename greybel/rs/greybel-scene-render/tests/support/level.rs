use std::sync::Arc;

use greybel_terminal_extension::{Command, SceneFrame, SceneKind, SceneLayer};

use super::ReferenceScene;

impl ReferenceScene {
    pub const LEVEL_HEIGHT: u32 = 40;
    pub const LEVEL_WIDTH: u32 = 64;

    /// The frame `Show` makes of the commands of a `Level` scene of [`Self::LEVEL_WIDTH`] × [`Self::LEVEL_HEIGHT`]
    /// with the level images and the camera 32 units above the origin facing +x.
    pub fn show_level(commands: &[Command]) -> Arc<SceneFrame> {
        Self::show_world(SceneKind::Level, commands)
    }

    /// The frame of a `kind` scene as [`Self::show_level`] makes it.
    pub fn show_world(kind: SceneKind, commands: &[Command]) -> Arc<SceneFrame> {
        let mut layer = SceneLayer::default();
        let setup = Self::create_level_images().into_iter().chain([
            Command::Scene {
                kind,
                area: Self::scene_rectangle(Self::LEVEL_WIDTH, Self::LEVEL_HEIGHT),
                scale: 1.0,
                background: 0x1020_30ff,
            },
            Self::level_camera(0.0, 0.0, 32.0, 0.0),
        ]);

        for command in setup.chain(commands.iter().cloned()).chain([Command::Show]) {
            layer.apply(&command).expect("a valid level command");
        }

        layer.region_frame().scene.expect("a shown frame")
    }

    pub fn all_levels() -> Vec<Self> {
        vec![
            Self {
                name: "level-walls",
                commands: Self::create_room(),
            },
            Self {
                name: "level-planes",
                commands: Self::create_room()
                    .into_iter()
                    .chain(Self::create_planes())
                    .collect(),
            },
            Self {
                name: "level-billboards",
                commands: Self::create_billboards(),
            },
            Self {
                name: "level-background",
                commands: vec![
                    Command::Background {
                        object: 1,
                        image: 4,
                        turn_width: 64,
                        top: 0.0,
                    },
                    Self::level_camera(0.0, 0.0, 32.0, 22.5),
                    Self::wall(2, [128.0, -16.0, 128.0, 16.0], [0.0, 24.0], 255),
                ],
            },
            Self {
                name: "level-fade",
                commands: Self::create_room()
                    .into_iter()
                    .chain(Self::create_planes())
                    .chain([Command::Fade {
                        distance: 160.0,
                        level: 32,
                    }])
                    .collect(),
            },
            Self {
                name: "level-flash",
                commands: Self::create_room()
                    .into_iter()
                    .chain([Command::Flash { color: 0xff00_0080 }])
                    .collect(),
            },
            Self {
                name: "level-screen",
                commands: Self::create_room()
                    .into_iter()
                    .chain(Self::create_billboards())
                    .chain([Command::Flash { color: 0xff00_0080 }])
                    .chain(Self::create_screen())
                    .collect(),
            },
        ]
    }

    /// A screen layer: a status bar with a figure, a text and a line over the view, and a translucent panel.
    pub fn create_screen() -> Vec<Command> {
        let identity = Self::placement(0.0, 0.0, 0.0, 1.0, 1.0);

        vec![
            Command::Rectangle {
                object: 20,
                area: Self::shape_area(0.0, 30.0, 64.0, 10.0),
                fill: 0x4040_40ff,
                outline: Self::WHITE,
                outline_width: 1.0,
                placement: identity,
                order: 0,
            },
            Command::Sprite {
                object: 21,
                image: 3,
                source: Self::area(0, 0, 4, 8),
                has_pivot: true,
                pivot: Self::point(2.0, 8.0),
                placement: Self::placement(40.0, 39.0, 0.0, 1.0, 1.0),
                order: 1,
            },
            Command::Text {
                object: 22,
                text: "HP".to_owned(),
                size: 8,
                color: 0xffff_00ff,
                placement: Self::placement(3.0, 31.0, 0.0, 1.0, 1.0),
                order: 1,
            },
            Command::Segment {
                object: 23,
                x0: 30.0,
                y0: 4.0,
                x1: 34.0,
                y1: 4.0,
                color: Self::GREEN,
                width: 1.0,
                placement: identity,
                order: 1,
            },
            Command::Rectangle {
                object: 24,
                area: Self::shape_area(46.0, 2.0, 16.0, 8.0),
                fill: 0x0000_ff80,
                outline: 0,
                outline_width: 0.0,
                placement: identity,
                order: 2,
            },
        ]
    }

    /// A camera at `x`, `y`, `z` world units facing `angle` degrees with a 90° field of view.
    pub const fn level_camera(x: f64, y: f64, z: f64, angle: f64) -> Command {
        Self::pitched_camera(x, y, z, angle, 0.0)
    }

    /// A camera as [`Self::level_camera`] places it, looking `pitch` degrees up.
    pub const fn pitched_camera(x: f64, y: f64, z: f64, angle: f64, pitch: f64) -> Command {
        Command::LevelCamera {
            x,
            y,
            z,
            angle,
            pitch,
            field_of_view: 90.0,
        }
    }

    /// A wall of image 1 from `x0`, `y0` to `x1`, `y1` between `bottom` and `top`, in world units.
    pub const fn wall(object: u32, points: [f64; 4], heights: [f64; 2], light: u8) -> Command {
        let [x0, y0, x1, y1] = points;

        Command::Wall {
            object,
            image: 1,
            x0,
            y0,
            x1,
            y1,
            bottom: heights[0],
            top: heights[1],
            u: 0.0,
            v: 0.0,
            light,
        }
    }

    /// A billboard of image 3 standing at `x`, `y`, `z` world units, 4 units per texel.
    pub const fn billboard(object: u32, x: f64, y: f64, z: f64, light: u8) -> Command {
        Command::Billboard {
            object,
            image: 3,
            source: Self::area(0, 0, 4, 8),
            has_pivot: true,
            pivot: Self::point(2.0, 8.0),
            x,
            y,
            z,
            scale_x: 4.0,
            scale_y: 4.0,
            light,
        }
    }

    /// Image 1: a 32 × 32 red and white checker of 8 × 8 squares; 2: green and dark green; 3: a 4 × 8 blue figure
    /// with transparent corners; 4: a 16 × 8 sky, yellow at its left edge; 5: an 8 × 8 crate of red, white, blue and
    /// yellow quarters.
    pub fn create_level_images() -> Vec<Command> {
        let checker = |first: u16, second: u16| -> Vec<u16> {
            (0..1024)
                .map(|index| {
                    if (index % 32 / 8 + index / 32 / 8) % 2 == 0 {
                        first
                    } else {
                        second
                    }
                })
                .collect()
        };
        let figure = vec![
            4, 2, 2, 4, 2, 2, 2, 2, 2, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 4, 2, 2,
            4, 4, 2,
        ];
        let sky = (0..128)
            .map(|index| match index % 16 {
                0 => 7,
                column if column < 8 => 6,
                _ => 5,
            })
            .collect();

        vec![
            Command::Palette {
                colors: vec![
                    Self::RED,
                    Self::WHITE,
                    Self::BLUE,
                    0xffff_00ff,
                    0,
                    0x4060_c0ff,
                    0x80a0_e0ff,
                    0xffd0_00ff,
                    Self::GREEN,
                    0x0060_00ff,
                ],
            },
            Command::Image {
                image: 1,
                width: 32,
                height: 32,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                pixels: checker(0, 1),
            },
            Command::Image {
                image: 2,
                width: 32,
                height: 32,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                pixels: checker(8, 9),
            },
            Command::Image {
                image: 3,
                width: 4,
                height: 8,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                pixels: figure,
            },
            Command::Image {
                image: 4,
                width: 16,
                height: 8,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                pixels: sky,
            },
            Command::Image {
                image: 5,
                width: 8,
                height: 8,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                pixels: (0..64)
                    .map(|index| [0, 1, 2, 3][index % 8 / 4 + index / 32 * 2])
                    .collect(),
            },
        ]
    }

    /// Three walls of a room ahead of the camera, the far one darker.
    pub fn create_room() -> Vec<Command> {
        vec![
            Self::wall(1, [160.0, -64.0, 160.0, 64.0], [0.0, 64.0], 200),
            Self::wall(2, [16.0, -64.0, 160.0, -64.0], [0.0, 64.0], 255),
            Self::wall(3, [160.0, 64.0, 16.0, 64.0], [0.0, 64.0], 255),
        ]
    }

    /// The room's floor and ceiling.
    pub fn create_planes() -> Vec<Command> {
        let corners = [(16.0, -64.0), (160.0, -64.0), (160.0, 64.0), (16.0, 64.0)]
            .map(|(x, y)| Self::point(x, y))
            .to_vec();

        [(10, 0.0, 255), (11, 64.0, 128)]
            .into_iter()
            .map(|(object, z, light)| Command::Plane {
                object,
                image: 2,
                points: corners.clone(),
                z,
                u: 0.0,
                v: 0.0,
                light,
            })
            .collect()
    }

    /// A low wall hiding the lower part of a billboard behind it, a nearer billboard overlapping the farther one, and
    /// a dim one.
    pub fn create_billboards() -> Vec<Command> {
        vec![
            Self::wall(1, [64.0, -24.0, 64.0, 24.0], [0.0, 12.0], 255),
            Self::billboard(2, 112.0, 0.0, 0.0, 255),
            Self::billboard(3, 88.0, 10.0, 0.0, 255),
            Self::billboard(4, 72.0, -28.0, 0.0, 96),
        ]
    }
}
