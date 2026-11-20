use std::fmt::Write as _;

use greyhack_text_mesh_assets::TEXT_ASSETS;
use text_mesh_core::{
    Alignment, Color, FontWeight, LayoutChange, Length, LineHeight, Run, Style, TextComponent,
};

/// Describes a terminal line's runs by how they differ from the terminal's plain text.
pub(crate) struct StyleList<'a> {
    component: TextComponent<'a>,
    plain: Style,
}

impl<'a> StyleList<'a> {
    const RUN_LIMIT: usize = 12;
    /// Maximum characters per text run.
    const TEXT_LIMIT: usize = 60;

    pub(crate) fn new(component: TextComponent<'a>) -> Self {
        let plain = match component.parse("x").runs.first() {
            Some(Run::Text { style, .. }) => *style,
            _ => unreachable!("a letter parses to a text run"),
        };

        Self { component, plain }
    }

    /// `line`'s runs separated by ` | `, `None` for a line of plain text.
    pub(crate) fn describe(&self, line: &str) -> Option<String> {
        let runs = self.component.parse(line).runs;
        let is_plain = runs
            .iter()
            .all(|run| matches!(run, Run::Text { style, .. } if *style == self.plain));

        if is_plain {
            return None;
        }

        let mut text = runs
            .iter()
            .take(Self::RUN_LIMIT)
            .map(|run| self.run(run))
            .collect::<Vec<_>>()
            .join(" | ");

        if runs.len() > Self::RUN_LIMIT {
            let _ = write!(
                text,
                " | ... and {} more runs",
                runs.len() - Self::RUN_LIMIT
            );
        }

        Some(text)
    }

    /// `#RRGGBB`, with the alpha byte appended when it isn't opaque.
    pub(crate) fn color(Color { r, g, b, a }: Color) -> String {
        if a == 255 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }

    /// `value` rounded to two decimals, without trailing zeros.
    pub(crate) fn number(value: f32) -> String {
        format!("{}", (value * 100.0).round() / 100.0)
    }

    fn run(&self, run: &Run) -> String {
        match run {
            Run::Text { text, style } => {
                let visible_text: String = text.chars().take(Self::TEXT_LIMIT).collect();
                let cut = if text.chars().count() > Self::TEXT_LIMIT {
                    "..."
                } else {
                    ""
                };

                Self::with_properties(format!("{visible_text:?}{cut}"), &self.properties(style))
            }
            Run::Sprite {
                index,
                color,
                style,
            } => {
                let mut properties = self.properties(style);

                if *color != Color::new(255, 255, 255, 255) {
                    properties.insert(0, Self::color(*color));
                }

                Self::with_properties(format!("sprite={index}"), &properties)
            }
            Run::Position { x } => format!("pos={}", Self::length(*x)),
            Run::Space { width } => format!("space={}", Self::number(*width)),
            Run::Layout(change) => Self::layout(change),
            Run::LineBreak => "br".to_owned(),
        }
    }

    fn with_properties(head: String, properties: &[String]) -> String {
        if properties.is_empty() {
            head
        } else {
            format!("{head} {}", properties.join(" "))
        }
    }

    /// The properties of `style` that differ from plain text.
    #[expect(
        clippy::float_cmp,
        reason = "A style value differs from plain text's only where a tag set it, so equal values are identical"
    )]
    fn properties(&self, style: &Style) -> Vec<String> {
        let plain = &self.plain;
        let mut properties = Vec::new();
        let number = |name: &str, value: f32, plain: f32| {
            (value != plain).then(|| format!("{name}={}", Self::number(value)))
        };
        let asset = |name: &str, index: Option<u16>, names: &[std::borrow::Cow<'static, str>]| {
            index.map(|index| {
                let asset = names
                    .get(usize::from(index))
                    .map_or("?", |name| name.as_ref());

                format!("{name}=\"{asset}\"")
            })
        };

        if style.color != plain.color {
            properties.push(Self::color(style.color));
        }

        if style.bold {
            properties.push("bold".to_owned());
        }

        let weight = if style.bold {
            FontWeight::BOLD
        } else {
            plain.weight
        };

        if style.weight != weight {
            properties.push(format!("weight={}", style.weight.0));
        }

        if style.italic {
            properties.push("italic".to_owned());
        }

        for (name, color) in [
            ("underline", style.underline),
            ("strikethrough", style.strikethrough),
        ] {
            match color {
                Some(color) if color == style.color => properties.push(name.to_owned()),
                Some(color) => properties.push(format!("{name}={}", Self::color(color))),
                None => {}
            }
        }

        if let Some(color) = style.highlight {
            properties.push(format!("mark={}", Self::color(color)));
        }

        properties.extend(number("size", style.size, plain.size).map(|size| size + "px"));

        for (name, is_set) in [
            ("sub", style.subscript),
            ("sup", style.superscript),
            ("smallcaps", style.small_caps),
        ] {
            if is_set {
                properties.push(name.to_owned());
            }
        }

        properties.extend(number(
            "cspace",
            style.character_spacing,
            plain.character_spacing,
        ));
        properties.extend(number("mspace", style.mono_spacing, plain.mono_spacing));
        properties.extend(number(
            "voffset",
            style.vertical_offset,
            plain.vertical_offset,
        ));
        properties.extend(number("rotate", style.rotation, plain.rotation));
        properties.extend(number("scale", style.scale, plain.scale));

        if style.font != plain.font {
            properties.extend(asset("font", style.font, &TEXT_ASSETS.fonts));
        }

        if style.material != plain.material {
            properties.extend(asset("material", style.material, &TEXT_ASSETS.materials));
        }

        properties
    }

    fn length(length: Length) -> String {
        match length {
            Length::Pixels(value) => format!("{}px", Self::number(value)),
            Length::Percentage(value) => format!("{}%", Self::number(value)),
        }
    }

    fn layout(change: &LayoutChange) -> String {
        match *change {
            LayoutChange::Indent(length) => format!("indent={}", Self::length(length)),
            LayoutChange::IndentEnd => "/indent".to_owned(),
            LayoutChange::LineIndent(length) => format!("line-indent={}", Self::length(length)),
            LayoutChange::LineIndentEnd => "/line-indent".to_owned(),
            LayoutChange::Margin { left, right } => {
                let side = |length: Option<Length>| length.map_or("-".to_owned(), Self::length);

                format!("margin={},{}", side(left), side(right))
            }
            LayoutChange::MarginEnd => "/margin".to_owned(),
            LayoutChange::LineHeight(LineHeight::Pixels(value)) => {
                format!("line-height={}px", Self::number(value))
            }
            LayoutChange::LineHeight(LineHeight::Percentage { value, .. }) => {
                format!("line-height={}%", Self::number(value))
            }
            LayoutChange::LineHeightEnd => "/line-height".to_owned(),
            LayoutChange::Width(length) => format!("width={}", Self::length(length)),
            LayoutChange::WidthEnd => "/width".to_owned(),
            LayoutChange::Align(alignment) => format!(
                "align={}",
                match alignment {
                    Alignment::Left => "left",
                    Alignment::Center => "center",
                    Alignment::Right => "right",
                    Alignment::Justified => "justified",
                    Alignment::Flush => "flush",
                }
            ),
            LayoutChange::AlignEnd => "/align".to_owned(),
            LayoutChange::NoBreak(true) => "nobr".to_owned(),
            LayoutChange::NoBreak(false) => "/nobr".to_owned(),
        }
    }
}
