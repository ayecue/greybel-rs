//! A program a client drives step by step; `evaluation` evaluates code where it is stopped and `reply` writes its
//! replies, with the output since the previous one from [`OutputCursor`].

mod evaluation;
mod output;
mod reply;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::Duration;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_io::Key;
use greybel_runtime::protocol::{SourceBreakpoint, StopNotice, StopReason};
use greybel_runtime_client::RuntimeClient;
use greyhack_terminal_text::LineSplitRule;
use output::OutputCursor;
use tokio::time::Instant;

use super::command::{SessionCommand, SessionKind, SessionPhase, SessionReply};
use super::user_prompt::UserPrompt;
use crate::server::program::{
    InputReply, InputRequest, Outcome, ProgramEvent, ProgramRun, StopReport,
};
use crate::server::request::BreakpointRequest;

/// The session program's execution state and associated data.
enum ProgramState {
    Execution,
    /// Waiting for input that no preset line or key supplies.
    InputRequest(InputRequest),
    Stop(StopNotice),
    Exit(Outcome),
}

/// A program a client drives step by step: it reads input on request, and stops, continues and evaluates
/// code in a debug or REPL session.
pub struct ProgramSession {
    id: u32,
    kind: SessionKind,
    /// The program's file, where breakpoints without a path are.
    entry: Uri,
    program_run: ProgramRun,
    split_rule: LineSplitRule,
    watch: Vec<String>,
    /// Files with breakpoints, cleared when breakpoints are replaced.
    breakpoint_files: BTreeSet<Uri>,
    state: ProgramState,
    output: OutputCursor,
    user_prompt: Option<UserPrompt>,
    /// The outcome of the latest user prompt, included in the next reply.
    user_note: Option<String>,
}

impl ProgramSession {
    /// A session of `program_run`, whose breakpoints in `breakpoint_files` were set before its launch.
    pub fn new(
        kind: SessionKind,
        entry: Uri,
        program_run: ProgramRun,
        breakpoint_files: BTreeSet<Uri>,
        split_rule: LineSplitRule,
        watch: Vec<String>,
        user_prompt: Option<UserPrompt>,
    ) -> Self {
        Self {
            id: 0,
            kind,
            entry,
            program_run,
            split_rule,
            watch,
            breakpoint_files,
            state: ProgramState::Execution,
            output: OutputCursor::default(),
            user_prompt,
            user_note: None,
        }
    }

    pub const fn set_id(&mut self, id: u32) {
        self.id = id;
    }

    /// Notifies `changes` of the program's output.
    pub fn notify_changes_to(&self, changes: std::sync::Arc<tokio::sync::Notify>) {
        self.program_run.notify_changes_to(changes);
    }

    pub const fn is_over(&self) -> bool {
        matches!(self.state, ProgramState::Exit(_))
    }

    /// Waits for the program's next stop, input request or exit.
    pub async fn next_event(&mut self) -> ProgramEvent {
        self.program_run
            .next_event(Instant::now() + Duration::from_hours(24))
            .await
    }

    /// Updates the state with `event`; an input request goes to the user first when the session prompts the user.
    pub async fn record_event(&mut self, event: ProgramEvent) {
        match event {
            ProgramEvent::Exit(exit) => {
                self.state = ProgramState::Exit(self.program_run.outcome(exit, false));
            }
            ProgramEvent::Stop(notice) => self.state = ProgramState::Stop(notice),
            ProgramEvent::Input(request) => match self.prompt_user(&request).await {
                Some(reply) => request.respond(reply),
                None => self.state = ProgramState::InputRequest(request),
            },
            ProgramEvent::Deadline => {}
        }
    }

    /// Sets the breakpoints of `breakpoints`, clearing the files without any, and returns notes on the ones the
    /// runtime rejected.
    pub async fn set_breakpoints(
        &mut self,
        breakpoints: &BTreeMap<Uri, Vec<SourceBreakpoint>>,
    ) -> String {
        let stale_files: Vec<Uri> = self
            .breakpoint_files
            .iter()
            .filter(|uri| !breakpoints.contains_key(*uri))
            .cloned()
            .collect();

        for uri in stale_files {
            self.program_run
                .runtime()
                .set_breakpoints(&uri.to_string(), &[])
                .await;
        }

        self.breakpoint_files = breakpoints.keys().cloned().collect();

        Self::apply_breakpoints(self.program_run.runtime(), breakpoints).await
    }

    /// Sets `breakpoints` in `runtime` and returns notes on the ones it rejected.
    pub async fn apply_breakpoints(
        runtime: &RuntimeClient,
        breakpoints: &BTreeMap<Uri, Vec<SourceBreakpoint>>,
    ) -> String {
        let mut report = StopReport::new(Vec::new(), 1);

        for (uri, lines) in breakpoints {
            let verification = runtime.set_breakpoints(&uri.to_string(), lines).await;

            report.add_breakpoint_rejections(&FsProvider::display_path(uri), &verification);
        }

        let text = report.text();

        text.strip_suffix("The program didn't stop.")
            .unwrap_or(&text)
            .trim_end()
            .to_owned()
    }

    pub async fn terminate(&mut self) {
        if !matches!(self.state, ProgramState::Exit(_)) {
            let _ = self.program_run.terminate().await;
        }
    }

    pub async fn handle(&mut self, command: SessionCommand) -> SessionReply {
        match command {
            SessionCommand::Status { until_output } => self.status(until_output.as_deref()),
            SessionCommand::Report => self.reply().await,
            SessionCommand::Input { line, key } => match self.submit_input(line, key) {
                Ok(()) => self.status(None),
                Err(text) => self.refusal(&text),
            },
            SessionCommand::Pause => {
                if self.kind == SessionKind::Run {
                    return self.refusal("Pausing needs a session of kind `debug`.");
                }

                if matches!(self.state, ProgramState::Execution) {
                    self.program_run.runtime().pause();
                }

                self.status(None)
            }
            SessionCommand::Continue => match self.state {
                ProgramState::Stop(_) => {
                    self.state = ProgramState::Execution;
                    self.program_run.runtime().resume();

                    self.status(None)
                }
                _ => self.refusal("The program isn't stopped."),
            },
            SessionCommand::Step { mode } => match self.state {
                ProgramState::Stop(_) => {
                    self.state = ProgramState::Execution;
                    self.program_run.runtime().step(mode);

                    self.status(None)
                }
                _ => self.refusal("The program isn't stopped; pause it first."),
            },
            SessionCommand::Evaluate {
                code,
                input,
                timeout,
            } => match self.state {
                ProgramState::Stop(_) => self.evaluate(code, input, timeout).await,
                _ => self.refusal(
                    "Code is evaluated where the program is stopped: at a breakpoint, a `debugger` statement or a \
                     pause, or at the end of a `repl` session's code.",
                ),
            },
            SessionCommand::Breakpoints { requests } => {
                let breakpoints = match BreakpointRequest::by_file(requests, &self.entry) {
                    Ok(breakpoints) => breakpoints,
                    Err(error) => return self.refusal(&error.to_string()),
                };
                let notes = self.set_breakpoints(&breakpoints).await;
                let count: usize = breakpoints.values().map(Vec::len).sum();
                let mut text = format!("Session {} has {count} breakpoints.", self.id);

                if !notes.is_empty() {
                    let _ = write!(text, "\n{notes}");
                }

                self.text_reply(text, false)
            }
            SessionCommand::Screen { inspection } => self.screen(&inspection),
            SessionCommand::End => {
                if !matches!(self.state, ProgramState::Exit(_)) {
                    let exit = self.program_run.terminate().await;

                    self.state = ProgramState::Exit(self.program_run.outcome(exit, false));
                }

                self.reply().await
            }
        }
    }

    /// Responds to a waiting read with `line` or `key`, or queues them for the next read or poll.
    fn submit_input(&mut self, line: Option<String>, key: Option<Key>) -> Result<(), String> {
        let reply = match (line, key) {
            (Some(line), None) => InputReply::Line(line),
            (None, Some(key)) => InputReply::Key(key),
            _ => return Err("Provide exactly one of `line` and `key`.".to_owned()),
        };

        match std::mem::replace(&mut self.state, ProgramState::Execution) {
            ProgramState::InputRequest(request) => request.respond(reply),
            ProgramState::Exit(outcome) => {
                self.state = ProgramState::Exit(outcome);

                return Err("The program has ended.".to_owned());
            }
            state => {
                self.state = state;

                match reply {
                    InputReply::Line(line) => self.program_run.input().add_lines([line]),
                    InputReply::Key(key) => self.program_run.input().press(key),
                }
            }
        }

        Ok(())
    }

    /// The user's input for `request` when the session prompts the user, else `None` with a note why not.
    async fn prompt_user(&mut self, request: &InputRequest) -> Option<InputReply> {
        let prompt = self.user_prompt.as_ref()?;

        match prompt.request(request).await {
            Ok(reply) => Some(reply),
            Err(failure) => {
                if failure.is_unsupported() {
                    self.user_prompt = None;
                }

                self.user_note = Some(failure.to_string());

                None
            }
        }
    }

    /// Whether a `repl` session stopped at the end of its code, where code is evaluated.
    fn is_repl_ready(&self) -> bool {
        self.kind == SessionKind::Repl
            && matches!(&self.state, ProgramState::Stop(notice) if notice.reason == StopReason::Debugger)
    }

    pub const fn phase(&self) -> SessionPhase {
        match self.state {
            ProgramState::Execution => SessionPhase::Execution,
            ProgramState::InputRequest(_) => SessionPhase::InputRequest,
            ProgramState::Stop(_) => SessionPhase::Stop,
            ProgramState::Exit(_) => SessionPhase::Exit,
        }
    }
}
