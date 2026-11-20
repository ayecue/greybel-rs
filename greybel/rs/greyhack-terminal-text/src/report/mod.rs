//! Terminal style, layout, and rich-text tag diagnostics.

mod layout_check;
mod style_list;

use std::fmt::Write as _;

use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME, TEXT_ASSETS};
use layout_check::LayoutCheck;
use style_list::StyleList;
use text_mesh_core::{LineSplitRule, TagIssueKind, TerminalOutput};

use crate::view::TerminalView;

/// The terminal at the end of a program, laid out in a window, with its printed lines.
pub struct TerminalReport {
    view: TerminalView,
    rich_lines: Vec<String>,
    split_rule: LineSplitRule,
}

impl TerminalReport {
    const NOTE_LIMIT: usize = 60;
    const STYLE_LINE_LIMIT: usize = 150;

    /// Lays out `rich_lines` (the screen's lines, before Grey Hack splits long ones by `split_rule`) in a
    /// `width` × `height` window that shows the end of the output.
    #[must_use]
    pub fn new(rich_lines: &[String], split_rule: LineSplitRule, width: f32, height: f32) -> Self {
        let mut view = TerminalView::new(width, height);

        view.set_split_rule(split_rule);
        view.set_text(&rich_lines.join("\n"));

        Self {
            view,
            rich_lines: rich_lines.to_vec(),
            split_rule,
        }
    }

    #[must_use]
    pub const fn view(&self) -> &TerminalView {
        &self.view
    }

    /// One entry per line with markup, numbered like the terminal's lines: its text runs with the styles that
    /// differ from the terminal's, sprites, positions and layout changes.
    #[must_use]
    pub fn styles(&self) -> String {
        let list = StyleList::new(TERMINAL_THEME.component(&TEXT_ASSETS));
        let entries: Vec<String> = self
            .view
            .lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                list.describe(line.text())
                    .map(|text| format!("{}: {text}", index + 1))
            })
            .collect();
        let mut text = format!(
            "Unlisted lines are plain {} at {}px.",
            StyleList::color(TERMINAL_THEME.text),
            StyleList::number(TERMINAL_THEME.font_size)
        );

        for entry in entries.iter().take(Self::STYLE_LINE_LIMIT) {
            text.push('\n');
            text.push_str(entry);
        }

        if entries.len() > Self::STYLE_LINE_LIMIT {
            let _ = write!(
                text,
                "\n... and {} more lines with markup.",
                entries.len() - Self::STYLE_LINE_LIMIT
            );
        }

        text
    }

    /// The window's visible lines, long printed lines Grey Hack split, each line's layout problems and the tags
    /// TextMesh Pro shows as text or changes.
    #[must_use]
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();

        notes.extend(self.window_note());
        notes.extend(self.split_notes());

        for (index, line) in self.view.lines().iter().enumerate() {
            let number = index + 1;

            notes.extend(
                LayoutCheck::new(line.layout(), TERMINAL_TEXT.frame.padding)
                    .problems()
                    .into_iter()
                    .map(|problem| format!("Line {number} {problem}.")),
            );
            notes.extend(Self::tag_notes_of(number, line.text()));
        }

        Self::limit(notes)
    }

    /// The tags TextMesh Pro shows as text or changes in `rich_lines` split by `split_rule`, without laying
    /// them out.
    #[must_use]
    pub fn tag_notes(rich_lines: &[String], split_rule: LineSplitRule) -> Vec<String> {
        let notes = rich_lines
            .iter()
            .flat_map(|line| {
                TerminalOutput::new(line)
                    .with_split_rule(split_rule)
                    .lines()
            })
            .enumerate()
            .flat_map(|(index, line)| Self::tag_notes_of(index + 1, &line))
            .collect();

        Self::limit(notes)
    }

    fn tag_notes_of(number: usize, text: &str) -> Vec<String> {
        TERMINAL_THEME
            .component(&TEXT_ASSETS)
            .inspect(text)
            .issues
            .into_iter()
            .map(|issue| match issue.kind {
                TagIssueKind::Literal => {
                    format!("Line {number}: TextMesh Pro shows `{}` as text.", issue.tag)
                }
                TagIssueKind::SizeOverCap { size, cap } => format!(
                    "Line {number}: `{}` asks for size {}; Grey Hack draws at most {}.",
                    issue.tag,
                    StyleList::number(size),
                    StyleList::number(cap)
                ),
            })
            .collect()
    }

    fn limit(mut notes: Vec<String>) -> Vec<String> {
        if notes.len() > Self::NOTE_LIMIT {
            let more = notes.len() - Self::NOTE_LIMIT;

            notes.truncate(Self::NOTE_LIMIT);
            notes.push(format!("... and {more} more notes."));
        }

        notes
    }

    fn window_note(&self) -> Option<String> {
        let view = &self.view;
        let lines = view.lines();
        let (top, bottom) = (view.scroll(), view.scroll() + view.height());
        let visible: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.top() + line.layout().height > top && line.top() < bottom)
            .map(|(index, _)| index + 1)
            .collect();

        match (visible.first(), visible.last()) {
            (Some(&first), Some(&last)) if last - first + 1 < lines.len() => Some(format!(
                "The {} × {} window shows lines {first}–{last} of {}; the others are scrolled out of view.",
                StyleList::number(view.width()),
                StyleList::number(view.height()),
                lines.len()
            )),
            _ => None,
        }
    }

    fn split_notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        let mut first = 1;
        let limit = match self.split_rule {
            LineSplitRule::Game => "Grey Hack's line length limit",
            LineSplitRule::Limits(_) => "the lineLimits setting",
        };

        for line in &self.rich_lines {
            let count = TerminalOutput::new(line)
                .with_split_rule(self.split_rule)
                .lines()
                .len();

            if count > 1 {
                notes.push(format!(
                    "Lines {first}–{} are one printed line of {} characters, split by {limit}.",
                    first + count - 1,
                    line.encode_utf16().count()
                ));
            }

            first += count;
        }

        notes
    }
}
