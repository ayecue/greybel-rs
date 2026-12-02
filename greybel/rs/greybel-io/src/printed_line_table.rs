use crate::types::PrintOptions;

const NEW_LINE: char = '\n';

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineCursor {
    #[default]
    Blank,
    InLine,
    BelowLine,
}

impl LineCursor {
    #[must_use]
    pub fn advance(self, text: &str, options: PrintOptions) -> Self {
        if options.new_line || text.ends_with(NEW_LINE) {
            Self::BelowLine
        } else if !text.is_empty() || options.replace {
            Self::InLine
        } else {
            self
        }
    }
}

/// A change a print made to the shown lines of a [`crate::TextScreen`], in the order it was made, so another view of
/// the same terminal can follow it without parsing the print again.
#[derive(Debug, Clone, PartialEq)]
pub enum ShownChange {
    Text { text: String, options: PrintOptions },
    RemoveLines { count: usize },
    ReplaceLine { index: usize, text: String },
}

/// The lines a program printed. Each printed line stays one line here, even when a conversion turns it into several,
/// as Grey Hack counts printed lines when lines are removed or replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintedLineTable {
    lines: Vec<String>,
    cursor: LineCursor,
}

impl Default for PrintedLineTable {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            cursor: LineCursor::Blank,
        }
    }
}

impl PrintedLineTable {
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// Applies `change` with `convert` turning each printed line's text into the text shown here.
    pub fn apply(&mut self, change: &ShownChange, convert: impl Fn(&str) -> String) {
        match change {
            ShownChange::Text { text, options } => self.print(text, *options, convert),
            ShownChange::RemoveLines { count } => self.remove_printed_lines(*count),
            ShownChange::ReplaceLine { index, text } => {
                self.replace_printed_line(*index, convert(text));
            }
        }
    }

    pub fn clear(&mut self) {
        self.lines = vec![String::new()];
        self.cursor = LineCursor::Blank;
    }

    pub fn remove_lines_over(&mut self, limit: usize) -> usize {
        let count = self.lines.len().saturating_sub(limit.max(1));

        self.lines.drain(..count);

        count
    }

    fn print(&mut self, text: &str, options: PrintOptions, convert: impl Fn(&str) -> String) {
        if options.replace {
            self.erase_line();
        }

        let mut parts = text.split(NEW_LINE).map(convert);

        if let (Some(first), Some(last)) = (parts.next(), self.lines.last_mut()) {
            last.push_str(&first);
        }

        self.lines.extend(parts);
        if options.new_line {
            self.lines.push(String::new());
        }

        self.cursor = self.cursor.advance(text, options);
    }

    /// Lines the program printed, without the open line below the last one.
    fn printed_line_count(&self) -> usize {
        match self.cursor {
            LineCursor::Blank => 0,
            LineCursor::InLine => self.lines.len(),
            LineCursor::BelowLine => self.lines.len() - 1,
        }
    }

    fn remove_printed_lines(&mut self, count: usize) {
        let line_count = self.printed_line_count().saturating_sub(count);

        self.lines.truncate(line_count);
        self.lines.push(String::new());
        self.cursor = if line_count == 0 {
            LineCursor::Blank
        } else {
            LineCursor::BelowLine
        };
    }

    fn replace_printed_line(&mut self, index: usize, text: String) {
        let count = self.printed_line_count();

        if index < count {
            self.lines[count - 1 - index] = text;
        }
    }

    fn erase_line(&mut self) {
        match self.cursor {
            LineCursor::Blank => return,
            LineCursor::BelowLine if self.lines.len() > 1 => {
                self.lines.pop();
            }
            LineCursor::InLine | LineCursor::BelowLine => {}
        }

        if let Some(last) = self.lines.last_mut() {
            last.clear();
        }
    }
}
