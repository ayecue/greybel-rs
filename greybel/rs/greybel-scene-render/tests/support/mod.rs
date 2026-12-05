mod level;
mod space;

use std::path::PathBuf;

use greybel_terminal_extension::{
    Area, Command, Placement, Point, Rgba, SceneFrame, SceneKind, SceneLayer, SceneRectangle,
    ShapeArea,
};

/// A scene the render tests draw and the PNG they compare it with in `references`.
pub struct ReferenceScene {
    pub name: &'static str,
    pub commands: Vec<Command>,
}

impl ReferenceScene {
    pub const BLUE: u32 = 0x0000_ffff;
    pub const GREEN: u32 = 0x00ff_00ff;
    pub const RED: u32 = 0xff00_00ff;
    pub const WHITE: u32 = 0xffff_ffff;

    /// The frame `Show` makes of the commands of a `width` × `height` scene.
    pub fn show(width: u32, height: u32, commands: &[Command]) -> std::sync::Arc<SceneFrame> {
        let mut layer = SceneLayer::default();
        let scene = Command::Scene {
            kind: SceneKind::Flat,
            area: Self::scene_rectangle(width, height),
            scale: 1.0,
            background: 0x1020_30ff,
        };

        for command in std::iter::once(&scene)
            .chain(commands)
            .chain([&Command::Show])
        {
            layer.apply(command).expect("a valid scene command");
        }

        layer.region_frame().scene.expect("a shown frame")
    }

    /// Compares `pixels` with the reference PNG, or writes it with `UPDATE_REFERENCES=1`.
    pub fn verify(&self, width: u32, height: u32, pixels: &[Rgba]) {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("references")
            .join(format!("{}.png", self.name));
        let rgba: Vec<u8> = pixels
            .iter()
            .flat_map(|color| [color.r, color.g, color.b, color.a])
            .collect();

        if std::env::var_os("UPDATE_REFERENCES").is_some() {
            let file = std::fs::File::create(&path).expect("a reference file");
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);

            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .and_then(|mut writer| writer.write_image_data(&rgba))
                .expect("a written reference");

            return;
        }

        let decoder = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(&path).unwrap_or_else(|_| {
                panic!("{}: missing; run with UPDATE_REFERENCES=1", path.display())
            }),
        ));
        let mut reader = decoder.read_info().expect("a PNG");
        let mut buffer = vec![0; reader.output_buffer_size().expect("a buffer size")];
        let info = reader.next_frame(&mut buffer).expect("a frame");

        assert_eq!((info.width, info.height), (width, height), "{}", self.name);
        assert!(
            buffer[..info.buffer_size()] == rgba[..],
            "{}: differs from {}",
            self.name,
            path.display()
        );
    }

    pub const fn shape_area(x: f64, y: f64, width: f64, height: f64) -> ShapeArea {
        ShapeArea {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn area(x: i32, y: i32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// `width` × `height` scene pixels at the canvas region's top left.
    pub const fn scene_rectangle(width: u32, height: u32) -> SceneRectangle {
        SceneRectangle {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    pub const fn point(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// Placed at `x`, `y` scene pixels, rotated by `rotation` degrees, scaled by `scale_x` and `scale_y`.
    pub const fn placement(x: f64, y: f64, rotation: f64, scale_x: f64, scale_y: f64) -> Placement {
        Placement {
            x,
            y,
            rotation,
            scale_x,
            scale_y,
        }
    }

    /// A 4 × 4 image: red, green, blue and white quarters with a transparent pixel at its top left.
    pub fn create_image(image: u32) -> [Command; 2] {
        [
            Command::Palette {
                colors: vec![Self::RED, Self::GREEN, Self::BLUE, Self::WHITE, 0],
            },
            Self::image(image, None),
        ]
    }

    /// The 4 × 4 image of [`Self::create_image`] with the pivot `pivot`, after its palette.
    pub fn image(image: u32, pivot: Option<Point>) -> Command {
        Command::Image {
            image,
            width: 4,
            height: 4,
            has_pivot: pivot.is_some(),
            pivot: pivot.unwrap_or(Self::point(0.0, 0.0)),
            pixels: vec![4, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3],
        }
    }

    /// A sprite of `source` of image `image` at `x`, `y`; without `pivot` it follows its image's pivot.
    pub const fn sprite(
        object: u32,
        image: u32,
        source: Area,
        pivot: Option<Point>,
        x: f64,
        y: f64,
    ) -> Command {
        Command::Sprite {
            object,
            image,
            source,
            has_pivot: pivot.is_some(),
            pivot: match pivot {
                Some(pivot) => pivot,
                None => Self::point(0.0, 0.0),
            },
            placement: Self::placement(x, y, 0.0, 1.0, 1.0),
            order: 0,
        }
    }

    pub fn all() -> Vec<Self> {
        vec![
            Self::sprites(),
            Self::shapes(),
            Self::tiles(),
            Self::camera(),
            Self::pivots(),
        ]
    }

    fn sprites() -> Self {
        let sprite = |object: u32, pivot: Point, placement: Placement| Command::Sprite {
            object,
            image: 1,
            source: Self::area(0, 0, 4, 4),
            has_pivot: true,
            pivot,
            placement,
            order: 0,
        };
        let mut commands = Self::create_image(1).to_vec();

        commands.extend([
            sprite(
                1,
                Self::point(0.0, 0.0),
                Self::placement(1.0, 1.0, 0.0, 1.0, 1.0),
            ),
            sprite(
                2,
                Self::point(0.0, 0.0),
                Self::placement(7.0, 1.0, 0.0, 2.0, 1.0),
            ),
            sprite(
                3,
                Self::point(2.0, 2.0),
                Self::placement(19.0, 3.0, 90.0, 1.0, 1.0),
            ),
            sprite(
                4,
                Self::point(0.0, 0.0),
                Self::placement(29.0, 1.0, 0.0, -1.0, 2.0),
            ),
            sprite(
                5,
                Self::point(2.0, 2.0),
                Self::placement(34.0, 9.0, 45.0, 2.0, 2.0),
            ),
            sprite(
                6,
                Self::point(0.0, 0.0),
                Self::placement(1.0, 9.0, 0.0, 3.0, 3.0),
            ),
            Command::Tint {
                object: 6,
                color: 0xffff_ff80,
            },
            sprite(
                7,
                Self::point(0.0, 0.0),
                Self::placement(4.0, 12.0, 0.0, 1.0, 1.0),
            ),
            Command::Order {
                object: 7,
                order: 1,
            },
            Command::Tint {
                object: 7,
                color: 0x8080_80ff,
            },
        ]);

        Self {
            name: "sprites",
            commands,
        }
    }

    fn shapes() -> Self {
        let identity = Self::placement(0.0, 0.0, 0.0, 1.0, 1.0);

        Self {
            name: "shapes",
            commands: vec![
                Command::Rectangle {
                    object: 1,
                    area: Self::shape_area(1.0, 1.0, 10.0, 6.0),
                    fill: Self::RED,
                    outline: Self::WHITE,
                    outline_width: 1.0,
                    placement: identity,
                    order: 0,
                },
                Command::Circle {
                    object: 2,
                    center: Self::point(18.0, 9.0),
                    radius: 6.0,
                    fill: Self::GREEN,
                    outline: Self::BLUE,
                    outline_width: 2.0,
                    placement: identity,
                    order: 0,
                },
                Command::Polygon {
                    object: 3,
                    points: vec![
                        Self::point(0.0, 0.0),
                        Self::point(6.0, 2.0),
                        Self::point(4.0, 8.0),
                        Self::point(-2.0, 6.0),
                    ],
                    fill: 0x0000_ff80,
                    outline: 0,
                    outline_width: 0.0,
                    placement: Self::placement(2.0, 6.0, 0.0, 1.0, 1.0),
                    order: 1,
                },
                Command::Segment {
                    object: 4,
                    x0: 1.0,
                    y0: 16.0,
                    x1: 30.0,
                    y1: 21.0,
                    color: Self::WHITE,
                    width: 1.0,
                    placement: identity,
                    order: 2,
                },
                Command::Rectangle {
                    object: 5,
                    area: Self::shape_area(-3.0, -2.0, 6.0, 4.0),
                    fill: Self::GREEN,
                    outline: 0,
                    outline_width: 0.0,
                    placement: Self::placement(26.0, 18.0, 22.5, 1.0, 1.0),
                    order: 0,
                },
                Command::Segment {
                    object: 6,
                    x0: 28.0,
                    y0: 2.0,
                    x1: 28.0,
                    y1: 2.0,
                    color: Self::WHITE,
                    width: 2.0,
                    placement: identity,
                    order: 0,
                },
            ],
        }
    }

    fn tiles() -> Self {
        let mut commands = Self::create_image(1).to_vec();

        commands.push(Command::Tilemap {
            object: 1,
            image: 1,
            tile_width: 2,
            tile_height: 2,
            columns: 5,
            rows: 3,
            tiles: vec![1, 2, 3, 4, 0, 4, 3, 2, 1, 9, 2, 2, 0, 3, 3],
            placement: Self::placement(2.0, 2.0, 0.0, 2.0, 2.0),
            order: 0,
        });

        Self {
            name: "tiles",
            commands,
        }
    }

    fn camera() -> Self {
        let mut commands = Self::create_image(1).to_vec();

        commands.extend([
            Command::Sprite {
                object: 1,
                image: 1,
                source: Self::area(0, 0, 4, 4),
                has_pivot: true,
                pivot: Self::point(0.0, 0.0),
                placement: Self::placement(8.0, 4.0, 0.0, 1.0, 1.0),
                order: 0,
            },
            Command::Camera {
                x: 10.0,
                y: 6.0,
                zoom: 3.0,
            },
        ]);

        Self {
            name: "camera",
            commands,
        }
    }

    /// Sprites following their image's pivot: of an image with one, of one without (their own `pivot` field), after a
    /// `SetSprite` to a part of an image with one, turned, and after a `Pivot`; and one with a pivot of its own.
    fn pivots() -> Self {
        let source = Self::area(0, 0, 4, 4);
        let mut commands = Self::create_image(1).to_vec();

        commands.extend([
            Self::image(2, Some(Self::point(2.0, 4.0))),
            Self::image(3, None),
            Self::sprite(1, 2, source, None, 4.0, 8.0),
            Self::sprite(2, 2, source, Some(Self::point(0.0, 0.0)), 8.0, 4.0),
            Command::Sprite {
                object: 3,
                image: 1,
                source,
                has_pivot: false,
                pivot: Self::point(1.0, 1.0),
                placement: Self::placement(16.0, 5.0, 0.0, 1.0, 1.0),
                order: 0,
            },
            Self::sprite(4, 1, source, None, 24.0, 8.0),
            Command::SetSprite {
                object: 4,
                image: 2,
                source: Self::area(2, 2, 2, 2),
            },
            Command::Sprite {
                object: 5,
                image: 2,
                source,
                has_pivot: false,
                pivot: Self::point(0.0, 0.0),
                placement: Self::placement(34.0, 8.0, 90.0, 1.0, 1.0),
                order: 0,
            },
            Self::sprite(6, 3, source, None, 4.0, 18.0),
            Command::Pivot {
                image: 3,
                x: 4.0,
                y: 4.0,
            },
        ]);

        Self {
            name: "pivots",
            commands,
        }
    }
}
