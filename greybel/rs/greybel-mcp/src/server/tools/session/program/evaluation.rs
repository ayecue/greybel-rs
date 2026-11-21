use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::{Evaluation, EvaluationFailure};
use tokio::time::Instant;

use super::super::command::SessionReply;
use super::super::final_expression::FinalExpression;
use super::{ProgramSession, ProgramState};
use crate::server::program::ProgramEvent;

/// Code evaluated where the program is stopped, as in a `repl` session or at a breakpoint.
impl ProgramSession {
    /// The value of `code` evaluated where the program is stopped, and what it printed.
    pub(super) async fn evaluate(
        &mut self,
        code: String,
        input: Vec<String>,
        timeout: Duration,
    ) -> SessionReply {
        self.program_run.input().add_lines(input);

        let deadline = Instant::now() + timeout;
        let (parts, has_final_expression) = match FinalExpression::split(&code) {
            Some((statements, expression)) => {
                (vec![statements.to_owned(), expression.to_owned()], true)
            }
            None => (vec![code], false),
        };
        let mut text = String::new();

        for part in parts {
            match self.run_code(part, deadline).await {
                Some(result) => {
                    text.clear();

                    match result {
                        Ok(Some(value)) if !(has_final_expression && value.type_name == "null") => {
                            let _ = write!(text, "Value: {} ({})", value.value, value.type_name);
                        }
                        Ok(Some(_) | None) => text.push_str("Done."),
                        Err(failure) => {
                            let _ = write!(text, "Error: {failure}");

                            break;
                        }
                    }
                }
                None => return self.reply().await,
            }
        }

        let output = self.output.take_new(&self.program_run.screen());

        self.text_reply(format!("{text}{output}"), false)
    }

    /// Evaluates `code`, resuming at stops on the way, until it returns; `None` when the program ended or `deadline`
    /// passed, which ends it.
    async fn run_code(
        &mut self,
        code: String,
        deadline: Instant,
    ) -> Option<Result<Option<Evaluation>, EvaluationFailure>> {
        let mut evaluation = std::pin::pin!(self.program_run.runtime().evaluate(code));

        loop {
            tokio::select! {
                result = &mut evaluation => return Some(result),
                event = self.program_run.next_event(deadline) => match event {
                    ProgramEvent::Stop(_) => self.program_run.runtime().resume(),
                    ProgramEvent::Input(request) => match self.prompt_user(&request).await {
                        Some(reply) => request.respond(reply),
                        None => request.cancel(),
                    },
                    ProgramEvent::Exit(exit) => {
                        self.state = ProgramState::Exit(self.program_run.outcome(exit, false));

                        return None;
                    }
                    ProgramEvent::Deadline => {
                        let exit = self.program_run.terminate().await;

                        self.state = ProgramState::Exit(self.program_run.outcome(exit, true));

                        return None;
                    }
                },
            }
        }
    }
}
