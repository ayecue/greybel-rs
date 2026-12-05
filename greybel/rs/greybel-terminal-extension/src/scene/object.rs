use std::sync::Arc;

use crate::{
    Area, CommandError, LevelGeometry, MeshTriangle, MeshVertex, Placement, Point, Rgba, ShapeArea,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    pub content: ObjectContent,
    pub placement: Placement,
    pub order: i32,
    pub tint: Rgba,
    pub light: u8,
    pub is_visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ObjectContent {
    Sprite {
        image: u32,
        source: Area,
        pivot: Point,
        has_pivot: bool,
    },
    Shape {
        points: Vec<Point>,
        fill: Rgba,
        outline: Rgba,
        outline_width: f64,
    },
    Segment {
        start: Point,
        end: Point,
        color: Rgba,
        width: f64,
    },
    Text {
        text: String,
        size: u32,
        color: Rgba,
    },
    Tilemap {
        image: u32,
        tile_width: u32,
        tile_height: u32,
        columns: u32,
        rows: u32,
        tiles: Vec<u16>,
    },
    Wall {
        image: u32,
        start: Point,
        end: Point,
        bottom: f64,
        top: f64,
        u: f64,
        v: f64,
    },
    Plane {
        image: u32,
        points: Vec<Point>,
        z: f64,
        u: f64,
        v: f64,
    },
    Billboard {
        image: u32,
        source: Area,
        pivot: Point,
        has_pivot: bool,
        z: f64,
    },
    Mesh {
        image: u32,
        vertices: Arc<[MeshVertex]>,
        triangles: Arc<[MeshTriangle]>,
        z: f64,
        pitch: f64,
        roll: f64,
    },
    Background {
        image: u32,
        turn_width: u32,
        top: f64,
    },
}

impl SceneObject {
    pub const TRIANGLE_MEMORY: usize = 12;
    pub const VERTEX_MEMORY: usize = 20;

    pub(crate) const fn new(content: ObjectContent, placement: Placement, order: i32) -> Self {
        Self {
            content,
            placement,
            order,
            tint: Rgba::from_rgba(u32::MAX),
            light: u8::MAX,
            is_visible: true,
        }
    }

    /// Triangles of its shape: a polygon of n points n - 2, a segment 2, an outline 2 per side; a wall's segments and
    /// a plane's split fan with the fade distance `fade` (world units, 0 without a fade), a mesh its triangles, a
    /// billboard and a background 2.
    #[must_use]
    pub fn triangle_count(&self, fade: f64) -> u64 {
        match &self.content {
            ObjectContent::Shape {
                points,
                outline_width,
                ..
            } => {
                let count = points.len() as u64;

                count - 2 + if *outline_width > 0.0 { count * 2 } else { 0 }
            }
            ObjectContent::Wall { start, end, .. } => {
                LevelGeometry::count_segments(*start, *end, fade).saturating_mul(2)
            }
            ObjectContent::Plane { points, .. } => {
                LevelGeometry::count_plane_triangles(points, fade)
            }
            ObjectContent::Mesh { triangles, .. } => triangles.len() as u64,
            ObjectContent::Segment { .. }
            | ObjectContent::Billboard { .. }
            | ObjectContent::Background { .. } => 2,
            _ => 0,
        }
    }

    #[must_use]
    pub fn memory(&self) -> usize {
        match &self.content {
            ObjectContent::Tilemap { tiles, .. } => size_of_val(tiles.as_slice()),
            ObjectContent::Mesh {
                vertices,
                triangles,
                ..
            } => vertices.len() * Self::VERTEX_MEMORY + triangles.len() * Self::TRIANGLE_MEMORY,
            _ => 0,
        }
    }

    #[must_use]
    pub const fn image(&self) -> Option<u32> {
        match &self.content {
            ObjectContent::Sprite { image, .. }
            | ObjectContent::Tilemap { image, .. }
            | ObjectContent::Wall { image, .. }
            | ObjectContent::Plane { image, .. }
            | ObjectContent::Billboard { image, .. }
            | ObjectContent::Mesh { image, .. }
            | ObjectContent::Background { image, .. } => Some(*image),
            _ => None,
        }
    }
}

impl ObjectContent {
    pub const CIRCLE_POINT_COUNT: usize = 32;
    const CIRCLE_VECTORS: [(i32, i32); Self::CIRCLE_POINT_COUNT] = [
        (65536, 0),
        (64277, 12785),
        (60547, 25080),
        (54491, 36410),
        (46341, 46341),
        (36410, 54491),
        (25080, 60547),
        (12785, 64277),
        (0, 65536),
        (-12785, 64277),
        (-25080, 60547),
        (-36410, 54491),
        (-46341, 46341),
        (-54491, 36410),
        (-60547, 25080),
        (-64277, 12785),
        (-65536, 0),
        (-64277, -12785),
        (-60547, -25080),
        (-54491, -36410),
        (-46341, -46341),
        (-36410, -54491),
        (-25080, -60547),
        (-12785, -64277),
        (0, -65536),
        (12785, -64277),
        (25080, -60547),
        (36410, -54491),
        (46341, -46341),
        (54491, -36410),
        (60547, -25080),
        (64277, -12785),
    ];

    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Sprite { .. } => "sprite",
            Self::Shape { .. } => "shape",
            Self::Segment { .. } => "segment",
            Self::Text { .. } => "text",
            Self::Tilemap { .. } => "tile map",
            Self::Wall { .. } => "wall",
            Self::Plane { .. } => "plane",
            Self::Billboard { .. } => "billboard",
            Self::Mesh { .. } => "mesh",
            Self::Background { .. } => "background",
        }
    }

    #[must_use]
    pub const fn is_flat(&self) -> bool {
        matches!(
            self,
            Self::Sprite { .. }
                | Self::Shape { .. }
                | Self::Segment { .. }
                | Self::Text { .. }
                | Self::Tilemap { .. }
        )
    }

    #[must_use]
    pub fn pivot(&self, image_pivot: Option<Point>) -> Point {
        match self {
            Self::Sprite {
                source,
                pivot,
                has_pivot,
                ..
            }
            | Self::Billboard {
                source,
                pivot,
                has_pivot,
                ..
            } => match image_pivot {
                Some(image_pivot) if !has_pivot => Point {
                    x: image_pivot.x - f64::from(source.x),
                    y: image_pivot.y - f64::from(source.y),
                },
                _ => *pivot,
            },
            _ => Point { x: 0.0, y: 0.0 },
        }
    }

    pub(crate) fn create_rectangle(area: ShapeArea) -> Vec<Point> {
        let right = area.x + area.width;
        let bottom = area.y + area.height;

        vec![
            Point {
                x: area.x,
                y: area.y,
            },
            Point {
                x: right,
                y: area.y,
            },
            Point {
                x: right,
                y: bottom,
            },
            Point {
                x: area.x,
                y: bottom,
            },
        ]
    }

    pub(crate) fn create_circle(center: Point, radius: f64) -> Vec<Point> {
        Self::CIRCLE_VECTORS
            .iter()
            .map(|&(x, y)| Point {
                x: center.x + radius * (f64::from(x) / 65536.0),
                y: center.y + radius * (f64::from(y) / 65536.0),
            })
            .collect()
    }

    pub(crate) fn check_convexity(points: &[Point]) -> Result<(), CommandError> {
        let edges: Vec<(f64, f64)> = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(from, to)| (to.x - from.x, to.y - from.y))
            .filter(|&edge| edge != (0.0, 0.0))
            .collect();
        let mut direction = 0.0_f64;

        if edges.len() < 3 {
            return Err(CommandError::Convexity);
        }

        for (index, &(x, y)) in edges.iter().enumerate() {
            let (next_x, next_y) = edges[(index + 1) % edges.len()];
            let cross = x * next_y - y * next_x;

            if cross == 0.0 && x * next_x + y * next_y < 0.0 {
                return Err(CommandError::Convexity);
            }

            if cross != 0.0 {
                if direction != 0.0 && (direction > 0.0) != (cross > 0.0) {
                    return Err(CommandError::Convexity);
                }

                direction = cross;
            }
        }

        let sign_changes = |component: fn(&(f64, f64)) -> f64| {
            let signs: Vec<bool> = edges
                .iter()
                .map(component)
                .filter(|&value| value != 0.0)
                .map(|value| value > 0.0)
                .collect();

            signs
                .iter()
                .zip(signs.iter().cycle().skip(1))
                .filter(|(sign, next)| sign != next)
                .count()
        };

        if direction == 0.0 || sign_changes(|edge| edge.0) > 2 || sign_changes(|edge| edge.1) > 2 {
            return Err(CommandError::Convexity);
        }

        Ok(())
    }
}
