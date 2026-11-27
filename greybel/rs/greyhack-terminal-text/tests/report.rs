use std::fmt::Write as _;

use greyhack_terminal_text::{LineSplitRule, TerminalReport};

use crate::support::report::create_report;

#[test]
fn should_list_the_styles_of_lines_with_markup() {
    let report = create_report(
        &[
            "plain line",
            "<color=#FF0000><b>Error:</b></color> file missing",
            "aaa<pos=0>bbb",
            "<mark=#00FF0080><u>marked</u></mark> <sprite=0> <align=center>mid",
        ],
        600.0,
    );

    let styles = report.styles();

    assert_eq!(
        styles,
        "Unlisted lines are plain #00F0DD at 16.5px. Runs are separated by `|`: quoted text with the styles that differ from plain text, and layout tags where they start (`line-height=14px`) and end (`/line-height`).\n\
         2: \"Error:\" #FF0000 bold | \" file missing\"\n\
         3: \"aaa\" | pos=0px | \"bbb\"\n\
         4: \"marked\" underline mark=#00FF0080 | \" \" | sprite=0 | \" \" | align=center | \"mid\""
    );
}

#[test]
fn should_note_literal_tags_and_size_caps() {
    let report = create_report(&["<colr=red>typo</colr> and <size=80>huge</size>"], 600.0);

    let notes = report.notes();

    assert_eq!(
        notes,
        [
            "Line 1: TextMesh Pro shows `<colr=red>` as text.",
            "Line 1: TextMesh Pro shows `</colr>` as text.",
            "Line 1: `<size=80>` asks for size 80; Grey Hack draws at most 60.",
        ]
    );
}

#[test]
fn should_note_overlapping_glyphs_and_text_past_the_edge() {
    let report = create_report(&["aaa<pos=0>bbb", "<pos=1200>gone"], 600.0);

    let notes = report.notes();

    assert_eq!(
        notes,
        [
            "Line 1 draws 'b' over 'a' and 2 more pairs.",
            "Line 2 wraps onto 2 rows.",
            "Line 2 reaches 220 px past the right edge of the window.",
        ]
    );
}

#[test]
fn should_note_split_lines_and_lines_out_of_view() {
    let long = "word ".repeat(60);
    let mut lines = vec![long.as_str()];
    let rows: Vec<String> = (0..30).map(|row| format!("row {row}")).collect();

    lines.extend(rows.iter().map(String::as_str));

    let report = create_report(&lines, 300.0);

    let notes = report.notes();

    assert_eq!(
        notes[..2],
        [
            "The 1000 × 300 window shows lines 20–32 of 32; the others are scrolled out of view.",
            "Lines 1–2 are one printed line of 300 characters, split by Grey Hack's line length limit.",
        ]
    );
}

#[test]
fn should_note_tags_without_a_layout() {
    let lines = ["ok".to_owned(), "<colr=red>x".to_owned()];

    let notes = TerminalReport::tag_notes(&lines, LineSplitRule::Game);

    assert_eq!(notes, ["Line 2: TextMesh Pro shows `<colr=red>` as text."]);
}

#[test]
fn should_shorten_lines_of_many_runs() {
    let line = (0..20).fold(String::new(), |mut line, index| {
        let _ = write!(line, "<color=#{:02X}0000>x</color>", index * 10);

        line
    });
    let report = create_report(&[&line], 600.0);

    let styles = report.styles();

    assert!(
        styles.ends_with("\"x\" #6E0000 | ... and 8 more runs"),
        "{styles}"
    );
}

#[test]
fn should_count_lines_rows_and_characters() {
    let report = create_report(
        &[
            "<color=red>ab</color>",
            "<size=8><line-height=8px>row<br>row",
        ],
        600.0,
    );

    let summary = report.summary();

    assert_eq!(
        summary,
        "2 printed lines, shown as 2 terminal lines in 3 rows. The widest line has 6 visible characters; the \
         most tag characters in one line are 29; 56 characters in total."
    );
}

#[test]
fn should_leave_out_overlap_notes_on_request() {
    let line = "ab<pos=0>cd";

    let notes = (
        create_report(&[line], 600.0).notes(),
        create_report(&[line], 600.0)
            .without_overlap_notes()
            .notes(),
    );

    assert_eq!(
        notes,
        (
            vec!["Line 1 draws 'c' over 'a' and 1 more pairs.".to_owned()],
            Vec::<String>::new()
        )
    );
}
