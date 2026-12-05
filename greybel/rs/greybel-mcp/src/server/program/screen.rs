use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use greybel_io::{
    BatchSummary, Echo, InputFuture, Key, KeyPoll, LineChange, OutputLineTable, PrintOptions,
    Stdin, Stdout, TextScreen,
};
use greybel_runtime::protocol::GameFrame;
use greybel_terminal_extension::{CommandLine, TransactionResult};
use greyhack_terminal_text::{LineSplitRule, RgbaImage, render_plain_text};
use greyhack_terminal_video::{Frame, FrameFeed, FrameLog, RegionFrame};
use tokio::sync::Notify;

use super::KeyPress;
use super::command_log::CommandLog;
use super::extension_use::ExtensionUse;
use super::input::{InputKind, InputReply, ProgramInput};

pub struct ScreenCapture {
    pub plain: OutputLineTable,
    pub rich: TextScreen,
    split_rule: LineSplitRule,
    pub excess_units: usize,
    pub extension_use: ExtensionUse,
    pub line_offset: usize,
    /// Counts clears and line replacements, after which earlier positions no longer address the text.
    revision: u64,
    changes: Option<Arc<Notify>>,
    frames: Option<FrameLog>,
    /// Frame numbers with the program's print count up to the end of each frame.
    frame_print_totals: VecDeque<(usize, usize)>,
    print_total: usize,
    /// A Grey Hack image of prints that no recorded frame has yet.
    early_image: Option<(usize, RgbaImage)>,
    feed: Option<FrameFeed>,
    batch_units: usize,
    batch_prints: usize,
    has_batch_replacement: bool,
    batch_replace_count: usize,
    batch_show_count: usize,
    batch_work_time: Option<Duration>,
    batch_excess_units: usize,
    has_batch_command_lines: bool,
    /// The text the program printed, when the next print regroups a transaction's commands.
    original_text: Option<String>,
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
            plain: OutputLineTable::default(),
            rich: TextScreen::default(),
            split_rule,
            excess_units: 0,
            extension_use: ExtensionUse::default(),
            line_offset: 0,
            revision: 0,
            changes: None,
            frames: None,
            frame_print_totals: VecDeque::new(),
            print_total: 0,
            early_image: None,
            feed: None,
            batch_units: 0,
            batch_prints: 0,
            has_batch_replacement: false,
            batch_replace_count: 0,
            batch_show_count: 0,
            batch_work_time: None,
            batch_excess_units: 0,
            has_batch_command_lines: false,
            original_text: None,
            start: Instant::now(),
        }
    }

    #[must_use]
    pub fn with_frame_log(mut self) -> Self {
        self.frames = Some(FrameLog::default());

        self
    }

    pub fn find_frame_number(&self) -> Option<usize> {
        self.frames
            .as_ref()
            .map(FrameLog::next_number)
            .filter(|&next| next > 1)
            .map(|next| next - 1)
    }

    pub fn frames(&self) -> Option<&FrameLog> {
        self.frames.as_ref()
    }

    pub fn attach_feed(&mut self, feed: FrameFeed) {
        self.feed = Some(feed);
    }

    /// Frame times count from now: the program's start, after the runtime and world started.
    pub fn start_clock(&mut self) {
        self.start = Instant::now();
    }

    pub fn detach_feed(&mut self) {
        self.feed = None;
    }

    pub fn take_frames(&mut self) -> Option<FrameLog> {
        self.frames.take()
    }

    /// Grey Hack draws an image of the terminal after output arrives, so it shows the latest recorded frame.
    pub fn record_game_frame(&mut self, frame: &GameFrame) {
        let Ok(image) = RgbaImage::decode_png(&frame.png.0) else {
            return;
        };

        if let Some(feed) = &self.feed {
            let units = self
                .frames
                .as_ref()
                .and_then(|frames| frames.frames().last())
                .map_or(0, |frame| frame.units);

            feed.publish(Frame {
                time: Duration::from_micros(frame.time_microseconds),
                rich_lines: Vec::new(),
                units,
                prints: 0,
                has_replace: false,
                replace_count: 0,
                show_count: 0,
                work_time: None,
                image: Some(image.clone()),
                region_frame: RegionFrame::default(),
            });
        }

        let Some(frames) = &mut self.frames else {
            return;
        };
        let Some(print_count) = frame
            .print_count
            .and_then(|count| usize::try_from(count).ok())
        else {
            frames.attach_image(frames.next_number() - 1, image);

            return;
        };

        match self
            .frame_print_totals
            .iter()
            .find(|(_, total)| *total >= print_count)
        {
            Some(&(number, _)) => frames.attach_image(number, image),
            None => self.early_image = Some((print_count, image)),
        }
    }

    fn record_frame(&mut self) {
        let units = std::mem::take(&mut self.batch_units);
        let prints = std::mem::take(&mut self.batch_prints);
        let has_replacement = std::mem::take(&mut self.has_batch_replacement);
        let replace_count = std::mem::take(&mut self.batch_replace_count);
        let show_count = std::mem::take(&mut self.batch_show_count);
        let work_time = self.batch_work_time.take();

        let has_command_lines = std::mem::take(&mut self.has_batch_command_lines);

        if std::mem::take(&mut self.batch_excess_units) > 0 && has_command_lines {
            self.extension_use.overfull_update_count += 1;
        }

        self.print_total += prints;

        if self.frames.is_none() && self.feed.is_none() {
            return;
        }

        let frame = Frame {
            time: self.start.elapsed(),
            rich_lines: self.rich.lines().to_vec(),
            units,
            prints,
            has_replace: has_replacement,
            replace_count,
            show_count,
            work_time,
            image: None,
            region_frame: self.rich.scene_layer().region_frame(),
        };

        if let Some(feed) = &self.feed {
            feed.publish(frame.clone());
        }

        if let Some(frames) = &mut self.frames {
            let number = frames.next_number();

            frames.record(frame);
            self.frame_print_totals
                .push_back((number, self.print_total));

            if self.frame_print_totals.len() > FrameLog::FRAME_LIMIT {
                self.frame_print_totals.pop_front();
            }

            if let Some((_, image)) = self
                .early_image
                .take_if(|(print_count, _)| *print_count <= self.print_total)
            {
                frames.attach_image(number, image);
            }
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

    pub fn text(&self) -> String {
        self.plain.text()
    }

    fn clock_text(&self) -> Option<String> {
        if self.rich.is_extension_active() {
            let text = self.plain.text();

            return (!text.is_empty()).then_some(text);
        }

        let lines: Vec<&str> = self
            .plain
            .lines()
            .iter()
            .filter(|line| !CommandLine::is_line(line))
            .map(String::as_str)
            .collect();
        let has_program_output = lines.iter().any(|line| !line.is_empty());

        has_program_output.then(|| lines.join("\n"))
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
        let split_rule = self.split_rule;
        let original_text = self.original_text.take();
        let original = original_text.as_deref().unwrap_or(text);

        self.batch_units += original.encode_utf16().count();
        self.batch_prints += 1;
        self.has_batch_replacement |= options.replace;
        self.batch_replace_count += usize::from(options.replace);

        if self.rich.is_extension_active() && TextScreen::has_command_lines(original) {
            let log = &mut self.extension_use.command_log;
            let show_count = log.count(CommandLog::SHOW);

            self.has_batch_command_lines = true;
            self.extension_use.has_command_lines = true;
            log.record_text(original);
            self.batch_show_count += log.count(CommandLog::SHOW) - show_count;
        }

        let is_vanilla = !self.rich.is_extension_active();

        self.show(text, options, |line| {
            if is_vanilla {
                render_plain_text(&CommandLine::remove_prompt_line(line), split_rule)
            } else {
                render_plain_text(line, split_rule)
            }
        });
    }

    fn print_echo(&mut self, text: &str) {
        self.show(
            text,
            PrintOptions {
                new_line: true,
                replace: false,
            },
            str::to_owned,
        );
    }

    /// The rich screen parses the print once; the plain screen follows the lines it changed.
    fn show(&mut self, text: &str, options: PrintOptions, convert: impl Fn(&str) -> String) {
        let changes = self.rich.print(text, options);

        if options.replace
            || changes
                .iter()
                .any(|change| !matches!(change, LineChange::Text { .. }))
        {
            self.revision += 1;
        }

        for change in &changes {
            self.plain.apply(change, &convert);
        }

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
    pub input: Rc<ProgramInput>,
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
        let mut screen = self.screen.borrow_mut();

        screen.excess_units += excess_units;
        screen.batch_excess_units += excess_units;
    }

    fn report_regrouped_text(&self, original: &str) {
        self.screen.borrow_mut().original_text = Some(original.to_owned());
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.screen
            .borrow_mut()
            .extension_use
            .command_log
            .record_transaction(result);
    }

    fn flush(&self) {
        self.screen.borrow_mut().record_frame();
        self.input
            .start_clock_on_output(|| self.screen.borrow().clock_text());
    }

    fn clear(&self) {
        self.screen.borrow_mut().clear();
    }
}

pub struct ScreenStdin {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub input: Rc<ProgramInput>,
    pub down_key: RefCell<Option<KeyPress>>,
    /// The keys down for terminal-extension snapshots, oldest press first; several can be down at once.
    pub down_keys: RefCell<Vec<KeyPress>>,
}

impl ScreenStdin {
    /// A prompt the program waits at is output: it starts a key clock that waits for the first output, so keys can
    /// complete it.
    fn print_prompt(&self, prompt: &str) {
        self.screen
            .borrow_mut()
            .print(prompt, PrintOptions::OPEN_LINE);
        self.input
            .start_clock_on_output(|| self.screen.borrow().clock_text());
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
            let input = Rc::clone(&self.input);
            let screen = Rc::clone(&self.screen);

            return Box::pin(async move {
                input.await_clock_start().await;
                tokio::time::sleep_until(input.start() + press.time).await;
                input.record_read_key(press.key, screen.borrow().find_frame_number());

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

    /// Matches Grey Hack's terminal: `key` as its one tracked key, and for the message hook's snapshots every key press
    /// since the previous poll and every key that remains down, as several keys can be.
    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        if !self.input.is_clock_active() {
            return Box::pin(std::future::ready(Ok(KeyPoll::default())));
        }

        let elapsed = self.input.start().elapsed();
        let mut down_key = self.down_key.borrow_mut();
        let mut down_keys = self.down_keys.borrow_mut();
        let poll_key = self.input.read_poll_key();
        let mut presses: Vec<Key> = poll_key.into_iter().collect();
        let due_presses = self.input.drain_due_keys(elapsed);

        if let Some(press) = due_presses.last() {
            *down_key = Some(*press);
        }

        let key = poll_key.or_else(|| {
            due_presses
                .last()
                .copied()
                .or_else(|| down_key.filter(|press| press.time + press.duration > elapsed))
                .map(|press| press.key)
        });

        for press in &due_presses {
            down_keys.retain(|down| down.key != press.key);
            down_keys.push(*press);
        }

        down_keys.retain(|press| press.time + press.duration > elapsed);
        presses.extend(due_presses.iter().map(|press| press.key));

        let pressed_keys: Vec<Key> = down_keys.iter().map(|press| press.key).collect();

        if let Some(key) = presses.last().or(pressed_keys.last()) {
            self.input
                .record_poll_key(*key, self.screen.borrow().find_frame_number());
        }

        Box::pin(std::future::ready(Ok(KeyPoll {
            key,
            presses,
            pressed_keys,
        })))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        if !self.input.is_clock_active() {
            return Box::pin(std::future::ready(Ok(None)));
        }

        let poll_key = self.input.read_poll_key();
        let mut down_key = self.down_key.borrow_mut();
        let elapsed = self.input.start().elapsed();
        let latest_press = self.input.drain_due_keys(elapsed).pop();

        if latest_press.is_some() {
            *down_key = latest_press;
        }

        let key = poll_key.or_else(|| {
            latest_press
                .or_else(|| down_key.filter(|press| press.time + press.duration > elapsed))
                .map(|press| press.key)
        });

        if let Some(key) = key {
            self.input
                .record_poll_key(key, self.screen.borrow().find_frame_number());
        }

        Box::pin(std::future::ready(Ok(key)))
    }
}
