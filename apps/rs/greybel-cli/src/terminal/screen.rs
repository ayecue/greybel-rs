use std::cell::RefCell;
use std::io::{self, IsTerminal};
use std::rc::Rc;

use greybel_io::{Output, Screen, TextScreen};
use greybel_io_terminal::TerminalScreen;
use greybel_project::LineLimits as ProjectLineLimits;
use greyhack_terminal_text::{LineLimits, LineSplitRule, ansi_text, plain_text};

/// Program-output stdout renderer. Uses game-style ANSI rich text at terminal width for terminals and plain text otherwise,
/// with long lines split by `split_rule`.
pub struct RichTextScreen {
    screen: TerminalScreen,
    styled: bool,
    split_rule: LineSplitRule,
    /// Records the printed rich text, for a screenshot.
    capture: Option<Rc<RefCell<TextScreen>>>,
}

impl RichTextScreen {
    pub fn new(split_rule: LineSplitRule, capture: Option<Rc<RefCell<TextScreen>>>) -> Self {
        Self {
            screen: TerminalScreen::default(),
            styled: io::stdout().is_terminal(),
            split_rule,
            capture,
        }
    }

    /// The split_rule `run.lineLimits` of `greybel.json` sets.
    pub fn split_rule_of(limits: Option<&ProjectLineLimits>) -> LineSplitRule {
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
        if let Some(capture) = &self.capture {
            capture.borrow_mut().apply(batch);
        }

        let columns = if self.styled {
            crossterm::terminal::size().map_or(0, |(columns, _)| columns)
        } else {
            0
        };
        let batch: Vec<Output> = batch
            .iter()
            .map(|output| match output {
                Output::Print { text, options } => Output::Print {
                    text: if self.styled {
                        ansi_text(text, columns, self.split_rule)
                    } else {
                        plain_text(text, self.split_rule)
                    },
                    options: *options,
                },
                Output::Clear => Output::Clear,
            })
            .collect();

        self.screen.show(&batch);
    }
}
