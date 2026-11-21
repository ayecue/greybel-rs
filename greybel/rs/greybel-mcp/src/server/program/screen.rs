use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use greybel_io::{Echo, InputFuture, Key, PrintOptions, Stdin, Stdout, TextScreen};
use greyhack_terminal_text::{LineSplitRule, plain_text};
use tokio::sync::Notify;

use super::KeyPress;
use super::input::{InputKind, InputReply, ProgramInput};

/// Plain-text and rich-text terminal buffers of at most [`Self::LINE_LIMIT`] lines each.
pub struct ScreenCapture {
    pub plain: TextScreen,
    pub rich: TextScreen,
    split_rule: LineSplitRule,
    pub excess_units: usize,
    /// The number of lines removed from the start of `plain` to stay within the limit.
    pub line_offset: usize,
    /// Counts clears and line replacements, after which earlier positions no longer address the text.
    revision: u64,
    changes: Option<Arc<Notify>>,
}

/// The end of the plain text at one moment, from which [`ScreenCapture::text_after`] returns what followed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenPosition {
    revision: u64,
    /// Line number counted from the first line ever printed, removed ones included.
    line: usize,
    /// Byte offset in that line.
    column: usize,
}

impl ScreenCapture {
    pub const LINE_LIMIT: usize = 10_000;

    pub fn new(split_rule: LineSplitRule) -> Self {
        Self {
            plain: TextScreen::default(),
            rich: TextScreen::default(),
            split_rule,
            excess_units: 0,
            line_offset: 0,
            revision: 0,
            changes: None,
        }
    }

    /// Notifies `changes` of every print and clear.
    pub fn notify_changes_to(&mut self, changes: Arc<Notify>) {
        self.changes = Some(changes);
    }

    pub fn end(&self) -> ScreenPosition {
        let lines = self.plain.lines();

        ScreenPosition {
            revision: self.revision,
            line: self.line_offset + lines.len() - 1,
            column: lines.last().map_or(0, String::len),
        }
    }

    /// The plain text printed after `position`, from the first line still there when lines after it were removed;
    /// `None` when the terminal was cleared or a line was replaced since.
    pub fn text_after(&self, position: ScreenPosition) -> Option<String> {
        if position.revision != self.revision {
            return None;
        }

        let lines = self.plain.lines();
        let (index, column) = match position.line.checked_sub(self.line_offset) {
            Some(index) => (index, position.column),
            None => (0, 0),
        };
        let mut text = lines.get(index)?.get(column..)?.to_owned();

        for line in &lines[index + 1..] {
            text.push('\n');
            text.push_str(line);
        }

        Some(text)
    }

    /// The number of lines printed after `position` that were removed from the start of `plain`.
    pub const fn line_gap_after(&self, position: ScreenPosition) -> usize {
        self.line_offset.saturating_sub(position.line)
    }

    fn print(&mut self, text: &str, options: PrintOptions) {
        if options.replace {
            self.revision += 1;
        }

        self.plain
            .print(&plain_text(text, self.split_rule), options);
        self.rich.print(text, options);
        self.limit_lines();
    }

    /// Appends typed input unchanged and ends the line.
    fn print_echo(&mut self, text: &str) {
        let options = PrintOptions {
            new_line: true,
            replace: false,
        };

        self.plain.print(text, options);
        self.rich.print(text, options);
        self.limit_lines();
    }

    fn clear(&mut self) {
        self.plain.clear();
        self.rich.clear();
        self.revision += 1;
        self.notify();
    }

    fn limit_lines(&mut self) {
        self.line_offset += self.plain.remove_lines_over(Self::LINE_LIMIT);
        self.rich.remove_lines_over(Self::LINE_LIMIT);
        self.notify();
    }

    fn notify(&self) {
        if let Some(changes) = &self.changes {
            changes.notify_waiters();
        }
    }
}

pub struct ScreenStdout {
    pub screen: Rc<RefCell<ScreenCapture>>,
}

impl Stdout for ScreenStdout {
    fn print(&self, text: &str, options: PrintOptions) {
        self.screen.borrow_mut().print(text, options);
    }

    fn report_output_limit(&self, excess_units: usize) {
        self.screen.borrow_mut().excess_units += excess_units;
    }

    fn clear(&self) {
        self.screen.borrow_mut().clear();
    }
}

/// Stdin reading [`ProgramInput`] that echoes prompts and lines to the screen.
pub struct ScreenStdin {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub input: Rc<ProgramInput>,
    /// The key the latest poll returned; it stays down for its `duration`.
    pub down_key: RefCell<Option<KeyPress>>,
}

impl ScreenStdin {
    fn print_prompt(&self, prompt: &str) {
        self.screen
            .borrow_mut()
            .print(prompt, PrintOptions::OPEN_LINE);
    }

    /// What the terminal shows of a typed `line`.
    fn echo_text(line: &str, echo: Echo) -> String {
        match echo {
            Echo::Visible => line.to_owned(),
            Echo::Masked => "*".repeat(line.chars().count()),
            Echo::Hidden => String::new(),
        }
    }
}

impl Stdin for ScreenStdin {
    /// The next preset line; past them, the line an interactive session responds with, or an empty line.
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.print_prompt(prompt);

        if let Some(line) = self.input.next_line() {
            self.screen
                .borrow_mut()
                .print_echo(&Self::echo_text(&line, echo));

            return Box::pin(std::future::ready(Ok(line)));
        }

        let Some(response) = self.input.request(prompt, InputKind::Line(echo)) else {
            return Box::pin(std::future::ready(Err(ProgramInput::exhaustion())));
        };
        let screen = Rc::clone(&self.screen);

        Box::pin(async move {
            let line = match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::exhaustion()))?
            {
                InputReply::Line(line) => line,
                InputReply::Key(Key::Char(char)) => char.to_string(),
                InputReply::Key(_) => String::new(),
            };

            screen
                .borrow_mut()
                .print_echo(&Self::echo_text(&line, echo));

            Ok(line)
        })
    }

    /// The next key press, waiting for its time; past them, the key an interactive session responds with, else the
    /// first character of the next line.
    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.print_prompt(prompt);

        if let Some(press) = self.input.next_key() {
            let time = self.input.start() + press.at;

            return Box::pin(async move {
                tokio::time::sleep_until(time).await;

                Ok(press.key)
            });
        }

        if let Some(line) = self.input.next_line() {
            let key = line.chars().next().map_or(Key::Enter, Key::Char);

            return Box::pin(std::future::ready(Ok(key)));
        }

        let Some(response) = self.input.request(prompt, InputKind::Key) else {
            return Box::pin(std::future::ready(Err(ProgramInput::exhaustion())));
        };

        Box::pin(async move {
            match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::exhaustion()))?
            {
                InputReply::Key(key) => Ok(key),
                InputReply::Line(line) => Ok(line.chars().next().map_or(Key::Enter, Key::Char)),
            }
        })
    }

    /// Matches Grey Hack's terminal: returns the latest key press since the previous poll, or the key that remains down.
    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let mut down_key = self.down_key.borrow_mut();
        let elapsed = self.input.start().elapsed();
        let latest_press = self.input.drain_due_keys(elapsed).pop();

        if latest_press.is_some() {
            *down_key = latest_press;
        }

        let key = latest_press
            .or_else(|| down_key.filter(|press| press.at + press.duration > elapsed))
            .map(|press| press.key);

        Box::pin(std::future::ready(Ok(key)))
    }
}
