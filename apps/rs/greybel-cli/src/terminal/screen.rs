use std::cell::RefCell;
use std::io::{self, IsTerminal};
use std::rc::Rc;
use std::time::Instant;

use greybel_io::{Output, PrintOptions, Screen, TextScreen};
use greybel_io_terminal::TerminalScreen;
use greybel_project::LineLimits as ProjectLineLimits;
use greyhack_terminal_text::{LineLimits, LineSplitRule, render_ansi_text, render_plain_text};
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
    pub fn with_feed(mut self, feed: Option<FrameFeed>) -> Self {
        self.stream = feed.map(|feed| FrameStream {
            feed,
            start: Instant::now(),
        });

        self
    }

    pub fn set_extension_active(&self, is_active: bool) {
        self.text.borrow_mut().set_extension_active(is_active);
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
        let has_commands =
            self.text.borrow().is_extension_active() && TextScreen::has_commands(batch);
        let previous = self.text.borrow().text();

        self.text.borrow_mut().apply(batch);

        if let Some(stream) = &self.stream {
            let screen = self.text.borrow();

            stream.feed.publish(Frame {
                time: stream.start.elapsed(),
                rich_lines: screen.lines().to_vec(),
                units: batch
                    .iter()
                    .map(|output| match output {
                        Output::Print { text, .. } => text.encode_utf16().count(),
                        Output::Clear => 0,
                    })
                    .sum(),
                prints: batch
                    .iter()
                    .filter(|output| matches!(output, Output::Print { .. }))
                    .count(),
                has_replace: batch.iter().any(
                    |output| matches!(output, Output::Print { options, .. } if options.replace),
                ),
                replace_count: batch
                    .iter()
                    .filter(
                        |output| matches!(output, Output::Print { options, .. } if options.replace),
                    )
                    .count(),
                show_count: if has_commands {
                    TextScreen::count_shows(batch)
                } else {
                    0
                },
                work_time: None,
                image: None,
                region_layout: screen.scene_model().region_layout(),
            });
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
                },
            ]);

            return;
        }

        let batch: Vec<Output> = batch
            .iter()
            .map(|output| match output {
                Output::Print { text, options } => Output::Print {
                    text: if self.is_styled {
                        render_ansi_text(text, columns, self.split_rule)
                    } else {
                        render_plain_text(text, self.split_rule)
                    },
                    options: *options,
                },
                Output::Clear => Output::Clear,
            })
            .collect();

        self.screen.show(&batch);
    }
}
