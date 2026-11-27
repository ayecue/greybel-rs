use text_mesh_layout::{Element, ElementKind, Layout};

pub(crate) struct LayoutCheck<'a> {
    layout: &'a Layout,
    padding: f32,
}

impl<'a> LayoutCheck<'a> {
    const EDGE_TOLERANCE: f32 = 0.5;
    const OVERLAP_SHARE: f32 = 0.25;

    pub(crate) const fn new(layout: &'a Layout, padding: f32) -> Self {
        Self { layout, padding }
    }

    pub(crate) fn problems(&self, is_overlap_noted: bool) -> Vec<String> {
        let mut problems = Vec::new();
        let rows = self.layout.lines.len();

        if rows > 1 {
            problems.push(format!("wraps onto {rows} rows"));
        }

        let visible: Vec<&Element> = self
            .layout
            .elements
            .iter()
            .filter(|element| element.visible)
            .collect();
        let right = visible
            .iter()
            .map(|element| element.right)
            .fold(f32::MIN, f32::max);
        let left = visible
            .iter()
            .map(|element| element.left)
            .fold(f32::MAX, f32::min);

        let right_edge = self.layout.width + self.padding;

        if right > right_edge + Self::EDGE_TOLERANCE {
            problems.push(format!(
                "reaches {} px past the right edge of the window",
                (right - right_edge).ceil()
            ));
        }

        if left < -self.padding - Self::EDGE_TOLERANCE {
            problems.push(format!(
                "starts {} px left of the window's left edge",
                (-self.padding - left).ceil()
            ));
        }

        if is_overlap_noted {
            problems.extend(self.overlap(&visible));
        }

        problems
    }

    fn overlap(&self, visible: &[&Element]) -> Option<String> {
        let mut pairs = 0;
        let mut first = None;

        for row in 0..self.layout.lines.len() {
            let mut boxes: Vec<(usize, &Element)> = visible
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, element)| element.line == row && element.right > element.left)
                .collect();

            boxes.sort_by(|(_, a), (_, b)| a.left.total_cmp(&b.left));

            for (index, &(order, element)) in boxes.iter().enumerate() {
                for &(other_order, other) in &boxes[..index] {
                    let overlap_width = other.right.min(element.right) - element.left;
                    let narrower = (other.right - other.left).min(element.right - element.left);

                    if overlap_width > narrower * Self::OVERLAP_SHARE {
                        pairs += 1;
                        first.get_or_insert(if order > other_order {
                            (other, element)
                        } else {
                            (element, other)
                        });
                    }
                }
            }
        }

        let (earlier, later) = first?;
        let others = if pairs > 1 {
            format!(" and {} more pairs", pairs - 1)
        } else {
            String::new()
        };

        Some(format!(
            "draws {} over {}{others}",
            Self::format_element(later),
            Self::format_element(earlier)
        ))
    }

    fn format_element(element: &Element) -> String {
        match element.kind {
            ElementKind::Glyph { character, .. } => format!("{character:?}"),
            ElementKind::Sprite { index, .. } => format!("sprite {index}"),
        }
    }
}
