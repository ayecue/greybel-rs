use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::rc::Rc;

use greybel_io::{Echo, InputFuture, Key, PrintOptions, Stdin, Stdout, TextScreen};
use greyhack_terminal_text::{LineSplitRule, plain_text};

use super::KeyPress;

/// Plain-text and rich-text terminal buffers.
pub struct ScreenCapture {
    pub plain: TextScreen,
    pub rich: TextScreen,
    split_rule: LineSplitRule,
    pub excess_units: usize,
}

impl ScreenCapture {
    pub fn new(split_rule: LineSplitRule) -> Self {
        Self {
            plain: TextScreen::default(),
            rich: TextScreen::default(),
            split_rule,
            excess_units: 0,
        }
    }

    fn print(&mut self, text: &str, options: PrintOptions) {
        self.plain
            .print(&plain_text(text, self.split_rule), options);
        self.rich.print(text, options);
    }

    /// Appends typed input unchanged and ends the line.
    fn print_echo(&mut self, text: &str) {
        let options = PrintOptions {
            new_line: true,
            replace: false,
        };

        self.plain.print(text, options);
        self.rich.print(text, options);
    }

    fn clear(&mut self) {
        self.plain.clear();
        self.rich.clear();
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

/// Stdin backed by preloaded lines and timed key presses that echoes prompts and supplied lines to the screen.
pub struct ScreenStdin {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub lines: Rc<RefCell<VecDeque<String>>>,
    pub keys: Rc<RefCell<VecDeque<KeyPress>>>,
    /// The key the latest poll returned; it stays down for its `duration`.
    pub down_key: RefCell<Option<KeyPress>>,
    /// Program start; key press times count from it.
    pub start: tokio::time::Instant,
}

impl ScreenStdin {
    /// Prints `prompt` and removes the next preloaded line. Exhaustion returns `UnexpectedEof`, which the program's
    /// input intrinsic converts to an empty line.
    fn next_line(&self, prompt: &str) -> io::Result<String> {
        self.screen
            .borrow_mut()
            .print(prompt, PrintOptions::OPEN_LINE);

        self.lines.borrow_mut().pop_front().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "The program reads more input than it was given.",
            )
        })
    }
}

impl Stdin for ScreenStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        let line = self.next_line(prompt).inspect(|line| {
            let echo = match echo {
                Echo::Visible => line.clone(),
                Echo::Masked => "*".repeat(line.chars().count()),
                Echo::Hidden => String::new(),
            };

            self.screen.borrow_mut().print_echo(&echo);
        });

        Box::pin(std::future::ready(line))
    }

    /// The next key press, waiting for its time; without key presses, the first character of the next line.
    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        let Some(press) = self.keys.borrow_mut().pop_front() else {
            let key = self
                .next_line(prompt)
                .map(|line| line.chars().next().map_or(Key::Enter, Key::Char));

            return Box::pin(std::future::ready(key));
        };

        self.screen
            .borrow_mut()
            .print(prompt, PrintOptions::OPEN_LINE);

        let time = self.start + press.at;

        Box::pin(async move {
            tokio::time::sleep_until(time).await;

            Ok(press.key)
        })
    }

    /// As Grey Hack's terminal: the last key pressed since the previous poll, else the key still down.
    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let mut keys = self.keys.borrow_mut();
        let mut down_key = self.down_key.borrow_mut();
        let elapsed = self.start.elapsed();
        let mut latest_press = None;

        while keys.front().is_some_and(|press| press.at <= elapsed) {
            latest_press = keys.pop_front();
        }

        if latest_press.is_some() {
            *down_key = latest_press;
        }

        let key = latest_press
            .or_else(|| down_key.filter(|press| press.at + press.duration > elapsed))
            .map(|press| press.key);

        Box::pin(std::future::ready(Ok(key)))
    }
}
