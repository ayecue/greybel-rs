use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::Echo;
use greyhack_terminal_video::FrameSelection;
use rmcp::model::ContentBlock;

use super::super::command::SessionReply;
use super::{ProgramSession, ProgramState};
use crate::server::program::{
    FrameSheet, InputKind, InputRequest, ScreenCapture, StopReport, TerminalInspection,
};
use crate::server::request::{LaunchFailureText, Location};

impl ProgramSession {
    pub(super) fn format_summary(&self) -> String {
        match &self.state {
            ProgramState::Execution => "is running.".to_owned(),
            ProgramState::InputRequest(request) => Self::format_input_request(request),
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
                    StopReport::to_reason_text(notice.reason)
                )
            }
            ProgramState::Exit(outcome) => {
                let summary = outcome
                    .format_summary(Duration::ZERO)
                    .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

                format!("has ended. {summary}")
            }
        }
    }

    fn format_input_request(request: &InputRequest) -> String {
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

    pub(super) async fn report(&mut self) -> SessionReply {
        let id = self.id;
        let mut text = match &self.state {
            ProgramState::Stop(notice) if !self.is_repl_ready() => {
                let details =
                    StopReport::describe(self.program_run.runtime(), notice, &self.watch).await;

                format!("Session {id} is stopped {details}")
            }
            _ => format!("Session {id} {}", self.format_summary()),
        };

        if let Some(note) = self.user_note.take() {
            let _ = write!(text, "\n{note}");
        }

        if let ProgramState::Exit(outcome) = &self.state {
            let _ = write!(text, "\n\nTerminal:\n{}", outcome.screen);

            return SessionReply {
                is_final: true,
                ..self.compose_reply(text, false)
            };
        }

        text.push_str(&self.output.take_new_output(&self.program_run.screen()));

        self.compose_reply(text, false)
    }

    pub(super) fn report_status(&self, until_output: Option<&str>) -> SessionReply {
        let has_output_match = until_output.is_some_and(|text| {
            self.output
                .has_new_output_match(&self.program_run.screen(), text)
        });

        SessionReply {
            contents: Vec::new(),
            has_output_match,
            ..self.compose_reply(String::new(), false)
        }
    }

    pub(super) async fn report_screen(
        &mut self,
        inspection: &TerminalInspection,
        frames: Option<(FrameSelection, bool)>,
    ) -> SessionReply {
        let (text, image, choice) = {
            let screen = self.program_run.screen();
            let (sections, image) = inspection.create_contents(
                screen.rich.lines(),
                self.split_rule,
                screen.excess_units,
            );
            let offset = match screen.line_offset {
                0 => String::new(),
                count => format!(
                    " (the latest {} lines; {count} earlier lines were removed)",
                    ScreenCapture::LINE_LIMIT
                ),
            };
            let choice = frames
                .zip(screen.frames())
                .map(|((selection, is_separate), log)| {
                    let sheet = FrameSheet::new(
                        selection,
                        is_separate,
                        self.split_rule,
                        inspection.width,
                        inspection.height,
                    );
                    let choice = sheet.select(&log.list_from(self.next_frame));

                    self.next_frame = log.next_number();

                    (sheet, choice)
                });

            (
                format!("Terminal{offset}:\n{}{sections}", screen.plain.text()),
                image,
                choice,
            )
        };
        let (frame_text, frame_images) = match choice {
            Some((sheet, choice)) => sheet.create_contents(choice).await,
            None => (String::new(), Vec::new()),
        };
        let mut contents = vec![ContentBlock::text(format!("{text}{frame_text}"))];

        contents.extend(image);
        contents.extend(frame_images);

        SessionReply {
            contents,
            ..self.compose_reply(String::new(), false)
        }
    }

    pub(super) fn refuse(&self, text: &str) -> SessionReply {
        self.compose_reply(format!("{text} Session {} is unchanged.", self.id), true)
    }

    pub(super) fn compose_reply(&self, text: String, is_error: bool) -> SessionReply {
        SessionReply {
            contents: vec![ContentBlock::text(text)],
            is_error,
            is_final: false,
            phase: self.phase(),
            summary: self.format_summary(),
            has_output_match: false,
        }
    }
}
