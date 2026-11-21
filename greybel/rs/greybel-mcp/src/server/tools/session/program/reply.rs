use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::Echo;
use rmcp::model::ContentBlock;

use super::super::command::SessionReply;
use super::{ProgramSession, ProgramState};
use crate::server::program::{
    InputKind, InputRequest, ScreenCapture, StopReport, TerminalInspection,
};
use crate::server::request::{LaunchFailureText, Location};

/// A session's replies: its state in one line, an input request, where it stopped, its output since the previous
/// reply and its terminal.
impl ProgramSession {
    /// The state in one line, after `Session <id> `.
    pub(super) fn summary(&self) -> String {
        match &self.state {
            ProgramState::Execution => "is running.".to_owned(),
            ProgramState::InputRequest(request) => Self::input_request_text(request),
            ProgramState::Stop(_) if self.is_repl_ready() => {
                "is ready: evaluate code with session_evaluate.".to_owned()
            }
            ProgramState::Stop(notice) => {
                let place = notice.location.as_ref().map_or_else(
                    || "an unknown location".to_owned(),
                    |location| {
                        Location {
                            uri: &location.uri,
                            line: location.line,
                            character: location.character,
                        }
                        .to_string()
                    },
                );

                format!(
                    "is stopped at {place} ({}).",
                    StopReport::reason(notice.reason)
                )
            }
            ProgramState::Exit(outcome) => {
                let summary = outcome
                    .summary(Duration::ZERO)
                    .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

                format!("has ended. {summary}")
            }
        }
    }

    fn input_request_text(request: &InputRequest) -> String {
        let prompt = request.prompt.trim();
        let after = if prompt.is_empty() {
            String::new()
        } else {
            format!(" after the prompt \"{prompt}\"")
        };

        match request.kind {
            InputKind::Line(Echo::Visible) => {
                format!("waits for a line of input{after}: send it with session_input `line`.")
            }
            InputKind::Line(Echo::Masked | Echo::Hidden) => format!(
                "waits for a line of hidden input{after}, such as a password: send it with session_input `line`."
            ),
            InputKind::Key => {
                format!("waits for a key press{after}: send it with session_input `key`.")
            }
        }
    }

    /// The state, where and how a debugger stop happened, what was printed since the previous reply, and the terminal
    /// once the program ended.
    pub(super) async fn reply(&mut self) -> SessionReply {
        let id = self.id;
        let mut text = match &self.state {
            ProgramState::Stop(notice) if !self.is_repl_ready() => {
                let details =
                    StopReport::describe(self.program_run.runtime(), notice, &self.watch).await;

                format!("Session {id} is stopped {details}")
            }
            _ => format!("Session {id} {}", self.summary()),
        };

        if let Some(note) = self.user_note.take() {
            let _ = write!(text, "\n{note}");
        }

        if let ProgramState::Exit(outcome) = &self.state {
            let _ = write!(text, "\n\nTerminal:\n{}", outcome.screen);

            return SessionReply {
                is_session_over: true,
                ..self.text_reply(text, false)
            };
        }

        text.push_str(&self.output.take_new(&self.program_run.screen()));

        self.text_reply(text, false)
    }

    /// The phase and one-line state, and whether the output since the previous report contains `until_output`.
    pub(super) fn status(&self, until_output: Option<&str>) -> SessionReply {
        let has_output_match =
            until_output.is_some_and(|text| self.output.has_new(&self.program_run.screen(), text));

        SessionReply {
            contents: Vec::new(),
            has_output_match,
            ..self.text_reply(String::new(), false)
        }
    }

    /// The terminal now, with the report and screenshot of `inspection`.
    pub(super) fn screen(&self, inspection: &TerminalInspection) -> SessionReply {
        let screen = self.program_run.screen();
        let (sections, image) =
            inspection.contents(screen.rich.lines(), self.split_rule, screen.excess_units);
        let offset = match screen.line_offset {
            0 => String::new(),
            count => format!(
                " (the latest {} lines; {count} earlier lines were removed)",
                ScreenCapture::LINE_LIMIT
            ),
        };
        let mut contents = vec![ContentBlock::text(format!(
            "Terminal{offset}:\n{}{sections}",
            screen.plain.text()
        ))];

        contents.extend(image);

        SessionReply {
            contents,
            ..self.text_reply(String::new(), false)
        }
    }

    pub(super) fn refusal(&self, text: &str) -> SessionReply {
        self.text_reply(format!("{text} Session {} is unchanged.", self.id), true)
    }

    pub(super) fn text_reply(&self, text: String, is_error: bool) -> SessionReply {
        SessionReply {
            contents: vec![ContentBlock::text(text)],
            is_error,
            is_session_over: false,
            phase: self.phase(),
            summary: self.summary(),
            has_output_match: false,
        }
    }
}
