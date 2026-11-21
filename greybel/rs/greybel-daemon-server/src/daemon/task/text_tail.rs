use std::collections::VecDeque;

/// A line-limited buffer of a program's text output.
pub(super) struct TextTail {
    lines: VecDeque<String>,
    limit: usize,
}

impl TextTail {
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            limit,
        }
    }

    pub(super) fn push(&mut self, line: String) {
        if self.lines.len() == self.limit {
            self.lines.pop_front();
        }

        self.lines.push_back(line);
    }

    pub(super) fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    pub(super) fn text(&self) -> String {
        self.lines().join("\n")
    }
}
