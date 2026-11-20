use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use greybel_core::{Dialect, NodeKind, ParserOptions};
use greybel_runtime::protocol::{Evaluation, EvaluationFailure};
use greybel_runtime_world::WorldSource;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use crate::server::program::{Program, ProgramEvent, ProgramRun};
use crate::server::request::LaunchFailureText;

/// The REPL sessions of a server, by id. Each session's program runs in a task of the server's `LocalSet`.
#[derive(Clone, Default)]
pub struct ReplTable {
    state: Arc<Mutex<ReplTableState>>,
}

#[derive(Default)]
struct ReplTableState {
    next_id: u32,
    sessions: BTreeMap<u32, mpsc::UnboundedSender<ReplCommand>>,
}

enum ReplCommand {
    Evaluate {
        code: String,
        input: Vec<String>,
        timeout: Duration,
        reply: oneshot::Sender<String>,
    },
    End {
        reply: oneshot::Sender<String>,
    },
}

/// A REPL session's program: it ran its code up to a `debugger` statement, where each evaluation runs.
struct ReplSession {
    program_run: ProgramRun,
}

impl ReplTable {
    pub const SESSION_LIMIT: usize = 8;

    /// Starts `program` in a world of `source` and waits until it stops at its `debugger` statement; returns the
    /// session id and the terminal text so far, or why it didn't stop.
    pub async fn start(
        &self,
        program: Program,
        source: &WorldSource,
        timeout: Duration,
    ) -> Result<(u32, String), String> {
        if self.lock().sessions.len() >= Self::SESSION_LIMIT {
            return Err(format!(
                "{} REPL sessions are open; end one with repl_end first.",
                Self::SESSION_LIMIT
            ));
        }

        let world = program
            .world(source)
            .await
            .map_err(|failure| LaunchFailureText(&failure).to_string())?;
        let mut program_run = program.start(world);

        match program_run.next_event(Instant::now() + timeout).await {
            ProgramEvent::Stop(_) => {}
            ProgramEvent::Exit(exit) => {
                let outcome = program_run.outcome(exit, false);
                let summary = outcome
                    .summary(timeout)
                    .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

                return Err(format!("{summary}\n\nTerminal:\n{}", outcome.screen));
            }
            ProgramEvent::Deadline => {
                let exit = program_run.terminate().await;
                let outcome = program_run.outcome(exit, true);

                return Err(format!(
                    "The code didn't reach its end within {} seconds.\n\nTerminal:\n{}",
                    timeout.as_secs_f64(),
                    outcome.screen
                ));
            }
        }

        let text = program_run.text();
        let (commands, receiver) = mpsc::unbounded_channel();
        let id = {
            let mut state = self.lock();

            state.next_id += 1;

            let id = state.next_id;

            state.sessions.insert(id, commands);

            id
        };
        let table = self.clone();

        tokio::task::spawn_local(async move {
            ReplSession { program_run }.serve(receiver).await;
            table.lock().sessions.remove(&id);
        });

        Ok((id, text))
    }

    /// Evaluates `code` in session `id` after adding `input` lines; returns the new terminal text and the value.
    pub async fn evaluate(
        &self,
        id: u32,
        code: String,
        input: Vec<String>,
        timeout: Duration,
    ) -> Result<String, String> {
        let (reply, response) = oneshot::channel();

        self.send(
            id,
            ReplCommand::Evaluate {
                code,
                input,
                timeout,
                reply,
            },
        )?;

        response.await.map_err(|_| Self::end_message(id))
    }

    /// Ends session `id` and returns its terminal text.
    pub async fn end(&self, id: u32) -> Result<String, String> {
        let (reply, response) = oneshot::channel();

        self.send(id, ReplCommand::End { reply })?;

        response.await.map_err(|_| Self::end_message(id))
    }

    fn send(&self, id: u32, command: ReplCommand) -> Result<(), String> {
        self.lock()
            .sessions
            .get(&id)
            .ok_or_else(|| format!("There is no REPL session {id}; start one with repl_start."))?
            .send(command)
            .map_err(|_| Self::end_message(id))
    }

    fn end_message(id: u32) -> String {
        format!("The REPL session {id} ended.")
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ReplTableState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ReplSession {
    async fn serve(mut self, mut commands: mpsc::UnboundedReceiver<ReplCommand>) {
        while let Some(command) = commands.recv().await {
            match command {
                ReplCommand::Evaluate {
                    code,
                    input,
                    timeout,
                    reply,
                } => {
                    let (text, is_session_over) = self.evaluate(code, input, timeout).await;
                    let _ = reply.send(text);

                    if is_session_over {
                        return;
                    }
                }
                ReplCommand::End { reply } => {
                    let exit = self.program_run.terminate().await;
                    let outcome = self.program_run.outcome(exit, false);

                    let _ = reply.send(format!(
                        "The session ended.\n\nTerminal:\n{}",
                        outcome.screen
                    ));

                    return;
                }
            }
        }

        let _ = self.program_run.terminate().await;
    }

    /// The terminal text `code` printed and its value, and whether the program ended. Code ending in an expression
    /// after other statements runs the statements first and returns the expression's value unless it is null, as
    /// MiniScript's REPL does.
    async fn evaluate(
        &mut self,
        code: String,
        input: Vec<String>,
        timeout: Duration,
    ) -> (String, bool) {
        let before = self.program_run.text();

        self.program_run.add_input(input);

        let deadline = Instant::now() + timeout;
        let (parts, has_final_expression) = match FinalExpression::split(&code) {
            Some((statements, expression)) => {
                (vec![statements.to_owned(), expression.to_owned()], true)
            }
            None => (vec![code], false),
        };
        let mut text = String::new();
        let mut is_session_over = false;

        for part in parts {
            match self.run_code(part, deadline, timeout).await {
                CodeResult::Value(result) => {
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
                CodeResult::SessionEnd(summary) => {
                    text = summary;
                    is_session_over = true;

                    break;
                }
            }
        }

        let after = self.program_run.text();
        let new_output = after.strip_prefix(before.as_str()).unwrap_or(&after);

        if !new_output.trim().is_empty() {
            let _ = write!(
                text,
                "\n\nPrinted:\n{}",
                new_output.trim_start_matches('\n')
            );
        }

        (text, is_session_over)
    }

    /// Evaluates `code` in the stopped frame, resuming at other stops, until it returns or the program ends.
    async fn run_code(&mut self, code: String, deadline: Instant, timeout: Duration) -> CodeResult {
        let mut evaluation = std::pin::pin!(self.program_run.controller().evaluate(code));

        loop {
            tokio::select! {
                result = &mut evaluation => return CodeResult::Value(result),
                event = self.program_run.next_event(deadline) => match event {
                    ProgramEvent::Stop(_) => self.program_run.controller().resume(),
                    ProgramEvent::Exit(exit) => {
                        let outcome = self.program_run.outcome(exit, false);
                        let summary = outcome
                            .summary(timeout)
                            .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

                        return CodeResult::SessionEnd(format!("{summary} The session ended."));
                    }
                    ProgramEvent::Deadline => {
                        let _ = self.program_run.terminate().await;

                        return CodeResult::SessionEnd(format!(
                            "The code was terminated after {} seconds. The session ended.",
                            timeout.as_secs_f64()
                        ));
                    }
                },
            }
        }
    }
}

/// The result of one evaluation in a session.
enum CodeResult {
    Value(Result<Option<Evaluation>, EvaluationFailure>),
    /// The program ended; the text says why.
    SessionEnd(String),
}

/// Splits code whose last statement is an expression.
struct FinalExpression;

impl FinalExpression {
    /// The statements before the last statement and the last statement, when there are statements before it and the
    /// last one is an expression statement, such as a call or `count + 1`.
    fn split(code: &str) -> Option<(&str, &str)> {
        let ast = greybel_core::parse(code, ParserOptions::new(Dialect::Greybel)).ok()?;
        let (&last, before) = ast.body().split_last()?;

        if before.is_empty() {
            return None;
        }

        let is_expression = matches!(
            ast.kind(last),
            NodeKind::CallStatement(_)
                | NodeKind::Call(_)
                | NodeKind::Identifier(_)
                | NodeKind::Member(_)
                | NodeKind::Index(_)
                | NodeKind::Slice(_)
                | NodeKind::Literal(_)
                | NodeKind::Unary(_)
                | NodeKind::Binary(_)
                | NodeKind::Logical(_)
                | NodeKind::Bitwise(_)
                | NodeKind::Isa(_)
                | NodeKind::Map(_)
                | NodeKind::List(_)
                | NodeKind::Parenthesis(_)
                | NodeKind::ComparisonGroup(_)
                | NodeKind::Template(_)
                | NodeKind::Ternary(_)
                | NodeKind::Coalesce(_)
                | NodeKind::TypeAssertion(_)
        );

        if !is_expression {
            return None;
        }

        let span = ast.span(last);
        let start = span.start as usize;

        Some((&code[..start], code.get(start..span.end as usize)?))
    }
}
