use text_mesh_core::{Alignment, Run, Text, TextAssetTable};
use text_mesh_test_support::styles::create_plain_style;

use crate::text_layout::test_support::create_primary_font;
use crate::{LineCause, Margin, TextLayout, TextSettings, VerticalAlignment};

fn create_layout(runs: Vec<Run>, width: f32) -> Vec<LineCause> {
    let fonts = text_mesh_test_support::fonts::create_font_set(vec![create_primary_font()], &[]);
    let settings = TextSettings {
        font_size: 16.5,
        alignment: Alignment::Left,
        vertical_alignment: VerticalAlignment::Top,
        character_spacing: 0.0,
        word_spacing: 0.0,
        line_spacing: 0.0,
        line_spacing_max: 0.0,
        paragraph_spacing: 0.0,
        word_wrapping: true,
        word_wrapping_ratios: 0.0,
        kerning: false,
        margin: Margin {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        },
    };
    let text = Text { runs };

    TextLayout::new(&fonts, &TextAssetTable::EMPTY, &settings)
        .layout(&text, width, 1000.0)
        .lines
        .into_iter()
        .map(|line| line.cause)
        .collect()
}

fn style() -> text_mesh_core::Style {
    create_plain_style(text_mesh_core::Color::WHITE, 16.5)
}

#[test]
fn should_record_an_explicit_line_break() {
    let causes = create_layout(
        vec![
            Run::Text {
                text: "a".to_owned(),
                style: style(),
            },
            Run::LineBreak,
            Run::Text {
                text: "b".to_owned(),
                style: style(),
            },
        ],
        1000.0,
    );

    assert_eq!(causes, [LineCause::Start, LineCause::Explicit]);
}

#[test]
fn should_record_a_width_wrap() {
    let causes = create_layout(
        vec![Run::Text {
            text: "aaaaaa a".to_owned(),
            style: style(),
        }],
        40.0,
    );

    assert!(causes.contains(&LineCause::Wrap), "{causes:?}");
    assert!(!causes.contains(&LineCause::Explicit), "{causes:?}");
}
