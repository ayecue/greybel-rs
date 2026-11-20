/// A triangle in device pixels (y down) with the barycentric weights of a point and their pixel gradients.
pub(crate) struct Triangle {
    points: [[f32; 2]; 3],
    area: f32,
}

impl Triangle {
    /// `None` for a degenerate triangle.
    pub(crate) fn new(points: [[f32; 2]; 3]) -> Option<Self> {
        let area = Self::edge(points[0], points[1], points[2]);

        (area != 0.0 && area.is_finite()).then_some(Self { points, area })
    }

    /// Pixel rows and columns whose centres the triangle may cover, clipped to `width` × `height`.
    pub(crate) fn bounds(&self, width: u32, height: u32) -> Option<([u32; 2], [u32; 2])> {
        let [a, b, c] = self.points;
        let low = |axis: usize| a[axis].min(b[axis]).min(c[axis]);
        let high = |axis: usize| a[axis].max(b[axis]).max(c[axis]);
        let clip = |value: f32, size: u32| value.clamp(0.0, size as f32) as u32;
        let columns = [clip(low(0) - 1.0, width), clip(high(0) + 1.0, width)];
        let rows = [clip(low(1) - 1.0, height), clip(high(1) + 1.0, height)];

        (columns[0] < columns[1] && rows[0] < rows[1]).then_some((columns, rows))
    }

    /// Barycentric weights of `point` when the triangle covers it. Points on an edge belong to one of the two
    /// triangles sharing it, as with GPU fill rules.
    pub(crate) fn cover(&self, point: [f32; 2]) -> Option<[f32; 3]> {
        let [a, b, c] = self.points;
        let edges = [(b, c), (c, a), (a, b)];
        let mut weights = [0.0; 3];

        for (index, (from, to)) in edges.into_iter().enumerate() {
            let value = Self::edge(from, to, point) / self.area;
            let direction = if self.area > 0.0 {
                [to[0] - from[0], to[1] - from[1]]
            } else {
                [from[0] - to[0], from[1] - to[1]]
            };
            let is_fill_edge = direction[1] < 0.0 || (direction[1] == 0.0 && direction[0] > 0.0);

            if value < 0.0 || (value == 0.0 && !is_fill_edge) {
                return None;
            }

            weights[index] = value;
        }

        Some(weights)
    }

    /// Barycentric weights at `point` without a coverage test.
    pub(crate) fn weights(&self, point: [f32; 2]) -> [f32; 3] {
        let [a, b, c] = self.points;

        [
            Self::edge(b, c, point) / self.area,
            Self::edge(c, a, point) / self.area,
            Self::edge(a, b, point) / self.area,
        ]
    }

    /// Change of the barycentric weights per pixel along x and along y.
    pub(crate) fn gradients(&self) -> [[f32; 3]; 2] {
        let [a, b, c] = self.points;
        let along_x = |from: [f32; 2], to: [f32; 2]| -(to[1] - from[1]) / self.area;
        let along_y = |from: [f32; 2], to: [f32; 2]| (to[0] - from[0]) / self.area;

        [
            [along_x(b, c), along_x(c, a), along_x(a, b)],
            [along_y(b, c), along_y(c, a), along_y(a, b)],
        ]
    }

    /// Interpolates per-vertex values with barycentric `weights`.
    pub(crate) fn interpolate<const N: usize>(
        values: &[[f32; N]; 3],
        weights: [f32; 3],
    ) -> [f32; N] {
        std::array::from_fn(|index| {
            values[0][index] * weights[0]
                + values[1][index] * weights[1]
                + values[2][index] * weights[2]
        })
    }

    fn edge(from: [f32; 2], to: [f32; 2], point: [f32; 2]) -> f32 {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    }
}
