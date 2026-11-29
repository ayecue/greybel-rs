use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use greybel_io::{BatchSummary, Echo, InputFuture, Key, PrintOptions, Stdin, Stdout, TextScreen};
use greybel_runtime::protocol::GameFrame;
use greyhack_terminal_text::{LineSplitRule, render_plain_text};
use greyhack_terminal_video::{Frame, FrameFeed, FrameLog};
use tokio::sync::Notify;

use super::KeyPress;
use super::input::{InputKind, InputReply, ProgramInput};

pub struct ScreenCapture {
    pub plain: TextScreen,
    pub rich: TextScreen,
    split_rule: LineSplitRule,
    pub excess_units: usize,
    pub line_offset: usize,
    /// Counts clears and line replacements, after which earlier positions no longer address the text.
    revision: u64,
    changes: Option<Arc<Notify>>,
    frames: Option<FrameLog>,
    game_frames: FrameLog,
    feed: Option<FrameFeed>,
    batch_units: usize,
    batch_prints: usize,
    has_batch_replacement: bool,
    batch_work_time: Option<Duration>,
    start: Instant,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenPosition {
    revision: u64,
    /// Line number counted from the first line ever printed, removed ones included.
    line: usize,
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
            frames: None,
            game_frames: FrameLog::default(),
            feed: None,
            batch_units: 0,
            batch_prints: 0,
            has_batch_replacement: false,
            batch_work_time: None,
            start: Instant::now(),
        }
    }

    #[must_use]
    pub fn with_frame_log(mut self) -> Self {
        self.frames = Some(FrameLog::default());

        self
    }

    pub fn frames(&self) -> Option<&FrameLog> {
        if self.game_frames.frames().is_empty() {
            self.frames.as_ref()
        } else {
            Some(&self.game_frames)
        }
    }

    pub fn attach_feed(&mut self, feed: FrameFeed) {
        self.feed = Some(feed);
    }

    /// Frame times count from now: the program's start, after the runtime and world started.
    pub fn start_clock(&mut self) {
        self.start = Instant::now();
    }

    /// Ends the stream after the frames sent so far.
    pub fn detach_feed(&mut self) {
        self.feed = None;
    }

    pub fn take_frames(&mut self) -> Option<FrameLog> {
        let game_frames = std::mem::take(&mut self.game_frames);

        if game_frames.frames().is_empty() {
            self.frames.take()
        } else {
            Some(game_frames)
        }
    }

    pub fn record_game_frame(&mut self, frame: &GameFrame) {
        let index = self.game_frames.next_number() - 1;
        let (units, prints, has_replacement) = self
            .frames
            .as_ref()
            .and_then(|frames| frames.frames().get(index))
            .map_or((0, 0, false), |frame| {
                (frame.units, frame.prints, frame.has_replace)
            });
        let Ok(mut frame) = Frame::from_png(
            Duration::from_micros(frame.time_microseconds),
            units,
            &frame.png.0,
        ) else {
            return;
        };

        frame.prints = prints;
        frame.has_replace = has_replacement;

        if let Some(feed) = &self.feed {
            feed.publish(frame.clone());
        }

        if self.frames.is_some() {
            self.game_frames.record(frame);
        }
    }

    fn record_frame(&mut self) {
        let units = std::mem::take(&mut self.batch_units);
        let prints = std::mem::take(&mut self.batch_prints);
        let has_replacement = std::mem::take(&mut self.has_batch_replacement);
        let work_time = self.batch_work_time.take();

        if self.frames.is_none() && self.feed.is_none() {
            return;
        }

        let frame = Frame {
            time: self.start.elapsed(),
            rich_lines: self.rich.lines().to_vec(),
            units,
            prints,
            has_replace: has_replacement,
            work_time,
            image: None,
        };

        if let Some(feed) = &self.feed {
            feed.publish(frame.clone());
        }

        if let Some(frames) = &mut self.frames {
            frames.record(frame);
        }
    }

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

    pub const fn line_gap_after(&self, position: ScreenPosition) -> usize {
        self.line_offset.saturating_sub(position.line)
    }

    fn print(&mut self, text: &str, options: PrintOptions) {
        if options.replace {
            self.revision += 1;
        }

        self.batch_units += text.encode_utf16().count();
        self.batch_prints += 1;
        self.has_batch_replacement |= options.replace;

        self.plain
            .print(&render_plain_text(text, self.split_rule), options);
        self.rich.print(text, options);
        self.limit_lines();
    }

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

    fn report_output_batch(&self, summary: BatchSummary) {
        let mut screen = self.screen.borrow_mut();

        if let Some(prints) = summary.prints {
            screen.batch_prints = prints;
            screen.has_batch_replacement = summary.is_replacement.unwrap_or(false);
        }

        screen.batch_work_time = summary.work_time;
    }

    fn report_output_limit(&self, excess_units: usize) {
        self.screen.borrow_mut().excess_units += excess_units;
    }

    fn flush(&self) {
        self.screen.borrow_mut().record_frame();
    }

    fn clear(&self) {
        self.screen.borrow_mut().clear();
    }
}

pub struct ScreenStdin {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub input: Rc<ProgramInput>,
    pub down_key: RefCell<Option<KeyPress>>,
}

impl ScreenStdin {
    fn print_prompt(&self, prompt: &str) {
        self.screen
            .borrow_mut()
            .print(prompt, PrintOptions::OPEN_LINE);
    }

    fn format_echo(line: &str, echo: Echo) -> String {
        match echo {
            Echo::Visible => line.to_owned(),
            Echo::Masked => "*".repeat(line.chars().count()),
            Echo::Hidden => String::new(),
        }
    }
}

impl Stdin for ScreenStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.print_prompt(prompt);

        if let Some(line) = self.input.next_line() {
            self.screen
                .borrow_mut()
                .print_echo(&Self::format_echo(&line, echo));

            return Box::pin(std::future::ready(Ok(line)));
        }

        let Some(response) = self.input.request(prompt, InputKind::Line(echo)) else {
            return Box::pin(std::future::ready(Err(
                ProgramInput::create_exhaustion_error(),
            )));
        };
        let screen = Rc::clone(&self.screen);

        Box::pin(async move {
            let line = match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::create_exhaustion_error()))?
            {
                InputReply::Line(line) => line,
                InputReply::Key(Key::Char(char)) => char.to_string(),
                InputReply::Key(_) => String::new(),
            };

            screen
                .borrow_mut()
                .print_echo(&Self::format_echo(&line, echo));

            Ok(line)
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.print_prompt(prompt);

        if let Some(press) = self.input.next_key() {
            let time = self.input.start() + press.time;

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
            return Box::pin(std::future::ready(Err(
                ProgramInput::create_exhaustion_error(),
            )));
        };

        Box::pin(async move {
            match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::create_exhaustion_error()))?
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
            .or_else(|| down_key.filter(|press| press.time + press.duration > elapsed))
            .map(|press| press.key);

        Box::pin(std::future::ready(Ok(key)))
    }
}
