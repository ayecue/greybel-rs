use crate::types::{Output, PrintOptions};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextScreen {
    lines: Vec<String>,
    cursor: LineCursor,
}

impl Default for TextScreen {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            cursor: LineCursor::Blank,
        }
    }
}

impl TextScreen {
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn apply(&mut self, batch: &[Output]) {
        for output in batch {
            match output {
                Output::Print { text, options } => self.print(text, *options),
                Output::Clear => self.clear(),
            }
        }
    }

    pub fn print(&mut self, text: &str, options: PrintOptions) {
        if options.replace {
            self.erase_line();
        }

        let mut parts = text.split(NEW_LINE);

        if let (Some(first), Some(last)) = (parts.next(), self.lines.last_mut()) {
            last.push_str(first);
        }

        self.lines.extend(parts.map(str::to_owned));
        if options.new_line {
            self.lines.push(String::new());
        }

        self.cursor = self.cursor.advance(text, options);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn remove_lines_over(&mut self, limit: usize) -> usize {
        let count = self.lines.len().saturating_sub(limit.max(1));

        self.lines.drain(..count);

        count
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
