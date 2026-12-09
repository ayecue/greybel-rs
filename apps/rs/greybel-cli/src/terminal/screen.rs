use std::cell::{Cell, RefCell};
use std::io::{self, IsTerminal};
use std::rc::Rc;
use std::time::{Duration, Instant};

use greybel_io::{Output, PrintOptions, Screen, TerminalUpdate, TextScreen};
use greybel_io_terminal::TerminalScreen;
use greybel_project::LineLimits as ProjectLineLimits;
use greyhack_terminal_text::{
    LineLimits, LineSplitRule, RgbaImage, render_ansi_text, render_plain_text,
};
use greyhack_terminal_video::{Frame, FrameFeed};

pub struct RichTextScreen {
    screen: TerminalScreen,
    /// Shared with the screenshot capture, so each batch is parsed once.
    text: Rc<RefCell<TextScreen>>,
    is_styled: bool,
    split_rule: LineSplitRule,
    stream: Option<FrameStream>,
}

struct FrameStream {
    feed: FrameFeed,
    start: Instant,
    has_game_frame: Rc<Cell<bool>>,
}

impl RichTextScreen {
    pub fn new(split_rule: LineSplitRule, capture: Option<Rc<RefCell<TextScreen>>>) -> Self {
        Self {
            screen: TerminalScreen::default(),
            text: capture.unwrap_or_default(),
            is_styled: io::stdout().is_terminal(),
            split_rule,
            stream: None,
        }
    }

    #[must_use]
    pub fn with_feed(mut self, feed: Option<FrameFeed>, has_game_frame: &Rc<Cell<bool>>) -> Self {
        self.stream = feed.map(|feed| FrameStream {
            feed,
            start: Instant::now(),
            has_game_frame: Rc::clone(has_game_frame),
        });

        self
    }

    pub fn set_extension_active(&self, is_active: bool) {
        self.text.borrow_mut().set_extension_active(is_active);
    }

    pub fn set_failure_visible(&self, is_visible: bool) {
        self.text.borrow_mut().set_failure_visible(is_visible);
    }

    fn publish(
        &self,
        stream: &FrameStream,
        batch: &[Output],
        update: &TerminalUpdate,
        has_commands: bool,
    ) {
        let screen = self.text.borrow();
        let prints = batch.iter().filter_map(|output| match output {
            Output::Print {
                text,
                options,
                original,
            } => Some((original.as_deref().unwrap_or(text), options)),
            Output::Clear => None,
        });
        let game_frame = update.game_frame.as_ref();
        let image = game_frame
            .and_then(|frame| frame.png.as_ref())
            .and_then(|png| RgbaImage::decode_png(&png.0).ok());

        if image.is_some() {
            stream.has_game_frame.set(true);
        }

        stream.feed.publish(Frame {
            time: stream.start.elapsed(),
            rich_lines: screen.lines().to_vec(),
            units: prints
                .clone()
                .map(|(text, _)| text.encode_utf16().count())
                .sum(),
            prints: update.prints.map_or_else(
                || prints.clone().count(),
                |prints| usize::try_from(prints).unwrap_or(usize::MAX),
            ),
            has_replace: prints.clone().any(|(_, options)| options.replace),
            replace_count: prints.filter(|(_, options)| options.replace).count(),
            show_count: if has_commands {
                TextScreen::count_shows(batch)
            } else {
                0
            },
            work_time: update.work_microseconds.map(Duration::from_micros),
            layout_time: game_frame
                .and_then(|frame| frame.layout_microseconds)
                .map(Duration::from_micros),
            image,
            region_layout: screen.scene_model().region_layout(),
        });
    }

    pub fn create_split_rule(limits: Option<&ProjectLineLimits>) -> LineSplitRule {
        limits.map_or(LineSplitRule::Game, |limits| {
            LineSplitRule::Limits(LineLimits::new(
                limits.text_per_line as usize,
                limits.tags_per_line.map(|limit| limit as usize),
            ))
        })
    }
}

impl Screen for RichTextScreen {
    fn report_output_limit(&self, excess_units: usize) {
        eprintln!(
            "Grey Hack discards the oldest {excess_units} characters of output printed between two terminal \
             updates: it sends at most 160000 at once."
        );
    }

    fn show(&self, batch: &[Output]) {
        self.show_batch(batch, Some(&TerminalUpdate::default()));
    }

    fn show_batch(&self, batch: &[Output], update: Option<&TerminalUpdate>) {
        let has_commands =
            self.text.borrow().is_extension_active() && TextScreen::has_commands(batch);
        let previous = self.text.borrow().text();

        self.text.borrow_mut().apply(batch);
        // Grey Hack's terminal shows an in-game run's failures.
        self.text.borrow_mut().take_hidden_failures();

        if let (Some(stream), Some(update)) = (&self.stream, update) {
            self.publish(stream, batch, update, has_commands);
        }

        let columns = if self.is_styled {
            crossterm::terminal::size().map_or(0, |(columns, _)| columns)
        } else {
            0
        };

        if has_commands {
            let text = self.text.borrow().text();

            if text == previous {
                return;
            }

            let text = if self.is_styled {
                render_ansi_text(&text, columns, self.split_rule)
            } else {
                render_plain_text(&text, self.split_rule)
            };

            self.screen.show(&[
                Output::Clear,
                Output::Print {
                    text,
                    options: PrintOptions::default(),
                    original: None,
                },
            ]);

            return;
        }

        let batch: Vec<Output> = batch
            .iter()
            .map(|output| match output {
                Output::Print { text, options, .. } => Output::Print {
                    text: if self.is_styled {
                        render_ansi_text(text, columns, self.split_rule)
                    } else {
                        render_plain_text(text, self.split_rule)
                    },
                    options: *options,
                    original: None,
                },
                Output::Clear => Output::Clear,
            })
            .collect();

        self.screen.show(&batch);
    }
}
