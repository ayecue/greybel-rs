use crate::support::imports::{limits, panel, screen};

#[test]
fn should_use_the_types_and_constants_of_the_imported_schema() {
    let screen = screen::Screen::default();
    let limits: limits::Limits = screen.limits;
    let level: limits::Level = screen.level;

    assert_eq!(
        (
            limits.text_per_line,
            limits.tags_per_line,
            level,
            screen.lines
        ),
        (256, None, limits::Level::Error, limits::MAX_LINES)
    );
}

#[test]
fn should_use_the_types_of_a_schema_imported_under_an_alias() {
    let panel = panel::Panel::default();
    let limits: limits::Limits = panel.limits;

    assert_eq!(
        (limits.text_per_line, panel.level),
        (256, limits::Level::Info)
    );
}
