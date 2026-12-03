mod command;
mod final_expression;
mod id;
mod program;
mod request;
mod start;
mod table;
mod user_prompt;

use std::fmt::Write as _;

use command::{SessionCommand, SessionKind, SessionReply};
use greybel_runtime::protocol::{LaunchFailure, StepMode};
use id::SessionId;
use request::{
    SessionBreakpointsRequest, SessionEndRequest, SessionEvaluateRequest, SessionInputRequest,
    SessionKindRequest, SessionListRequest, SessionScreenRequest, SessionSelectionRequest,
    SessionStartRequest, SessionStepRequest, SessionWait, SessionWaitRequest,
    SessionWaitSecondsRequest, StepRequest,
};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{Peer, RoleServer, tool, tool_router};
use start::SessionStart;
pub use table::SessionTable;

use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{
    KeyInput, LaunchFailureText, RequestError, RequestProject, SourceDocument, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum SessionError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error(
        "At most {} sessions run at once; end some with session_end first.",
        SessionTable::SESSION_LIMIT
    )]
    SessionCount,
    #[error("`all_entries` starts the `entries` of a `project`; give `project` without `entry`.")]
    AllEntriesSource,
    #[error("{0}")]
    Session(String),
    #[error(
        "`stream_port` is for one session; omit it with `all_entries` to give each a free port."
    )]
    StreamPort,
    #[error("The stream can't start: {message}")]
    Stream { message: String },
}

into_tool_contents!(SessionError);

#[tool_router(router = session_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Starts an interactive session: a GreyScript program in the simulated world, or the game with `in_game`, that the client drives call by call. Without `--allow-game`, `in_game` returns a tool error before any session starts. With access enabled but no responding hook, a session is created and can first report running; `session_start` or `session_wait` later reports that it ended with the hook connection failure, not a tool error, and never switches to simulation. Kinds: `run` takes input when the program requests it (session_input) and can be paused and resumed; `debug` also stops at breakpoints and `debugger` statements and can be stepped and inspected; `repl` runs the code to its end and evaluates code there (session_evaluate). With `group`, sessions are waited for, paused and ended together; `all_entries` starts every entry of a `project` in one group. Sessions of one seed share its world, so their programs see each other's files and services. Returns the world seed and scope, the session id, its state (running, waiting for input with the prompt, stopped with the location and variables, or ended) and the output. With `prompt_user`, the client prompts its user for the program's input; with `stream`, the terminal streams live over HTTP for players such as VLC or a browser. `features` selects the Greybel features the session enables (default all); without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback."
    )]
    async fn session_start(
        &self,
        Parameters(mut params): Parameters<SessionStartRequest>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, SessionError> {
        let kind = match params.kind {
            SessionKindRequest::Run => SessionKind::Run,
            SessionKindRequest::Debug => SessionKind::Debug,
            SessionKindRequest::Repl => SessionKind::Repl,
        };
        let mut group = params.group.clone();
        let sources = if params.all_entries {
            if params.source.project.is_none() || params.source.entry.is_some() {
                return Err(SessionError::AllEntriesSource);
            }

            if group.is_none() {
                group = params
                    .source
                    .project
                    .as_deref()
                    .map(RequestProject::resolve_folder_name);
            }

            std::mem::take(&mut params.source)
                .into_files()?
                .into_iter()
                .map(SourceDocument::File)
                .collect()
        } else if kind == SessionKind::Repl && params.source.is_empty() {
            vec![SourceDocument::Code(String::new())]
        } else {
            vec![std::mem::take(&mut params.source).into_source()?]
        };

        if params.stream_port.is_some() && sources.len() > 1 {
            return Err(SessionError::StreamPort);
        }

        if !self.sessions.has_capacity(sources.len()) {
            return Err(SessionError::SessionCount);
        }

        let mut ids = Vec::with_capacity(sources.len());
        let mut notes = String::new();

        for source in sources {
            let start = SessionStart {
                kind,
                source,
                request: &params,
                group: group.clone(),
            };

            match start
                .launch(&self.runtime, self.resolve_place(params.in_game)?, &peer)
                .await
            {
                Ok((session, info, note)) => {
                    ids.push(self.sessions.add(session, info));
                    notes.push_str(&note);
                }
                Err(failure) => {
                    self.sessions.end(&ids).await;

                    return Err(failure);
                }
            }
        }

        self.sessions
            .await_all_sessions(&ids, SessionWait::resolve_duration(params.wait_seconds))
            .await;

        let mut result = self.sessions.report(&ids, params.terminal.terminal).await;

        if !notes.is_empty() {
            result
                .content
                .push(ContentBlock::text(notes.trim_end().to_owned()));
        }

        Ok(result)
    }

    #[tool(
        description = "Gives a session's program input: a `line` for a waiting `user_input`, or a `key` for a waiting any-key `user_input` or for `poll_input`; when the program isn't waiting, it reads them next. Then lets it run like session_wait and returns its state and new output."
    )]
    async fn session_input(
        &self,
        Parameters(params): Parameters<SessionInputRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let key = params
            .key
            .as_deref()
            .map(|name| {
                KeyInput::parse_key(name).ok_or_else(|| RequestError::UnknownKey(name.to_owned()))
            })
            .transpose()?;

        self.sessions
            .send_and_report(
                &[params.session],
                || SessionCommand::Input {
                    line: params.line.clone(),
                    key,
                },
                params.wait_seconds,
                params.terminal.terminal,
            )
            .await
    }

    #[tool(
        description = "Lets the programs of a `session` or a `group` run until one of them stops, waits for input or ends, or with `until_output` until one of them prints that text, or until `wait_seconds` pass. Returns each session's state and the output printed since its previous reply. Programs run between calls; they only stop at breakpoints and wait for input."
    )]
    async fn session_wait(
        &self,
        Parameters(params): Parameters<SessionWaitRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let ids = params
            .selection
            .resolve_ids(|group| self.sessions.find_member_ids(group))?;

        self.sessions
            .await_sessions(
                &ids,
                params.until_output.as_deref(),
                SessionWait::resolve_duration(params.wait_seconds),
            )
            .await;

        Ok(self.sessions.report(&ids, params.terminal.terminal).await)
    }

    #[tool(
        description = "Pauses the running programs of a `run` or `debug` session, or of every such session of a `group`, and returns where each stopped with its call stack and variables. Use session_continue to resume; statement steps require `debug`."
    )]
    async fn session_pause(
        &self,
        Parameters(params): Parameters<SessionSelectionRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let ids = params
            .selection
            .resolve_ids(|group| self.sessions.find_member_ids(group))?;

        self.sessions
            .send_and_report(
                &ids,
                || SessionCommand::Pause,
                params.wait_seconds,
                params.terminal.terminal,
            )
            .await
    }

    #[tool(
        description = "Continues a stopped session's program and lets it run like session_wait; returns its state and new output."
    )]
    async fn session_continue(
        &self,
        Parameters(params): Parameters<SessionWaitSecondsRequest>,
    ) -> Result<CallToolResult, SessionError> {
        self.sessions
            .send_and_report(
                &[params.session],
                || SessionCommand::Continue,
                params.wait_seconds,
                params.terminal.terminal,
            )
            .await
    }

    #[tool(
        description = "Steps a stopped `debug` session's program to the next statement (`over`), into the called function (`into`) or out to the caller (`out`), and returns where it stopped with its variables."
    )]
    async fn session_step(
        &self,
        Parameters(params): Parameters<SessionStepRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let mode = match params.step.unwrap_or(StepRequest::Over) {
            StepRequest::Over => StepMode::Over,
            StepRequest::Into => StepMode::Into,
            StepRequest::Out => StepMode::Out,
        };

        self.sessions
            .send_and_report(
                &[params.session],
                || SessionCommand::Step { mode },
                params.wait_seconds,
                params.terminal.terminal,
            )
            .await
    }

    #[tool(
        description = "Evaluates GreyScript code where a session's program is stopped: at a breakpoint, `debugger` statement or pause, or at the end of a `repl` session's code. Statements run, a final expression's value is returned, and the output is shown; variables and functions persist."
    )]
    async fn session_evaluate(
        &self,
        Parameters(params): Parameters<SessionEvaluateRequest>,
    ) -> Result<CallToolResult, SessionError> {
        self.sessions
            .send_to_result(
                params.session,
                SessionCommand::Evaluate {
                    code: params.code,
                    input: params.input,
                    timeout: Program::resolve_timeout(params.timeout_seconds),
                },
            )
            .await
    }

    #[tool(
        description = "Replaces the breakpoints of a `debug` session; each has a `line` and optionally a `path`, `condition` and `hit_condition`, as for `run`."
    )]
    async fn session_breakpoints(
        &self,
        Parameters(params): Parameters<SessionBreakpointsRequest>,
    ) -> Result<CallToolResult, SessionError> {
        self.sessions
            .send_to_result(
                params.session,
                SessionCommand::Breakpoints {
                    requests: params.breakpoints,
                },
            )
            .await
    }

    #[tool(
        description = "Returns a session's terminal as it is now, with `terminal: \"none\"` to omit its text, with `report`, `screenshot`, `screenshot_path` and `images` as for `run`, and with `frames` images of the frames since the previous call, without letting the program run."
    )]
    async fn session_screen(
        &self,
        Parameters(params): Parameters<SessionScreenRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let frame_config = params
            .frames
            .as_ref()
            .map(|frames| frames.resolve_config(params.inspection.images))
            .transpose()?;
        let inspection = params.inspection.into_inspection();

        self.sessions
            .send_to_result(
                params.session,
                SessionCommand::Screen {
                    inspection: Box::new(inspection),
                    frame_config,
                },
            )
            .await
    }

    #[tool(
        description = "Lists the open sessions with their kind, group, program and state, without letting them run."
    )]
    async fn session_list(
        &self,
        Parameters(params): Parameters<SessionListRequest>,
    ) -> Result<String, SessionError> {
        let mut text = String::new();

        for (id, info) in self.sessions.list() {
            if params.group.is_some() && info.group != params.group {
                continue;
            }

            let summary = match self
                .sessions
                .send(id, SessionCommand::Status { until_output: None })
                .await
            {
                Ok(status) => status.summary,
                Err(message) => message,
            };
            let group = info
                .group
                .as_deref()
                .map(|group| format!(", group {group}"))
                .unwrap_or_default();

            let _ = writeln!(
                text,
                "Session {id} ({}{group}, {}) {summary}",
                info.kind.name(),
                info.program
            );
        }

        if text.is_empty() {
            text.push_str("No sessions are open.");
        }

        Ok(text.trim_end().to_owned())
    }

    #[tool(
        description = "Ends a session or every session of a `group`, terminating the programs, and returns their terminals."
    )]
    async fn session_end(
        &self,
        Parameters(params): Parameters<SessionEndRequest>,
    ) -> Result<CallToolResult, SessionError> {
        let ids = params
            .selection
            .resolve_ids(|group| self.sessions.find_member_ids(group))?;
        let mut replies = Vec::with_capacity(ids.len());

        for id in ids {
            replies.push(
                self.sessions
                    .send(
                        id,
                        SessionCommand::End {
                            terminal: params.terminal.terminal,
                        },
                    )
                    .await
                    .map_err(SessionError::Session)?,
            );
        }

        Ok(SessionReply::combine(replies))
    }
}
