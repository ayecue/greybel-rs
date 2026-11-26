mod layout_check;
mod style_list;

use std::fmt::Write as _;

use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME, TEXT_ASSETS};
use layout_check::LayoutCheck;
use style_list::StyleList;
use text_mesh_core::{LineSplitRule, TagIssueKind, TerminalOutput};

use crate::view::TerminalView;

pub struct TerminalReport {
    view: TerminalView,
    rich_lines: Vec<String>,
    split_rule: LineSplitRule,
}

impl TerminalReport {
    const NOTE_LIMIT: usize = 60;
    const STYLE_LINE_LIMIT: usize = 150;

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

    #[must_use]
    pub fn styles(&self) -> String {
        let list = StyleList::new(TERMINAL_THEME.create_component(&TEXT_ASSETS));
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
            StyleList::format_color(TERMINAL_THEME.text),
            StyleList::format_number(TERMINAL_THEME.font_size)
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
            notes.extend(Self::collect_tag_notes(number, line.text()));
        }

        Self::limit(notes)
    }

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
            .flat_map(|(index, line)| Self::collect_tag_notes(index + 1, &line))
            .collect();

        Self::limit(notes)
    }

    fn collect_tag_notes(number: usize, text: &str) -> Vec<String> {
        TERMINAL_THEME
            .create_component(&TEXT_ASSETS)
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
                    StyleList::format_number(size),
                    StyleList::format_number(cap)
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
                StyleList::format_number(view.width()),
                StyleList::format_number(view.height()),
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
