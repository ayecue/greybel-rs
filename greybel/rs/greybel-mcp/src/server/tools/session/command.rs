use std::time::Duration;

use greybel_io::Key;
use greybel_runtime::protocol::StepMode;
use rmcp::model::{CallToolResult, ContentBlock};

use crate::server::program::TerminalInspection;
use crate::server::request::BreakpointRequest;

/// How a session runs its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// Runs it; each `user_input` waits for input.
    Run,
    /// Runs it with the debugger: breakpoints, `debugger` statements, pausing and stepping.
    Debug,
    /// Runs its code to its end and stops there, where code is evaluated.
    Repl,
}

impl SessionKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Debug => "debug",
            Self::Repl => "repl",
        }
    }
}

pub enum SessionCommand {
    /// The phase and one-line state, and whether the output since the previous report contains `until_output`.
    Status {
        until_output: Option<String>,
    },
    /// The state, the stop's details and the output since the previous report.
    Report,
    Input {
        line: Option<String>,
        key: Option<Key>,
    },
    Pause,
    Continue,
    Step {
        mode: StepMode,
    },
    Evaluate {
        code: String,
        input: Vec<String>,
        timeout: Duration,
    },
    Breakpoints {
        requests: Vec<BreakpointRequest>,
    },
    Screen {
        inspection: TerminalInspection,
    },
    End,
}

/// The session program's execution phase, without associated data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Execution,
    InputRequest,
    Stop,
    Exit,
}

pub struct SessionReply {
    pub contents: Vec<ContentBlock>,
    pub is_error: bool,
    /// The program has exited and the session is no longer registered.
    pub is_session_over: bool,
    pub phase: SessionPhase,
    /// The state in one line, such as `is stopped at main.src:3:1 (breakpoint).`
    pub summary: String,
    /// The output since the previous report contains the requested text.
    pub has_output_match: bool,
}

impl SessionReply {
    /// One result of `replies`: their texts in one text block, then their other contents.
    pub fn combine(replies: Vec<Self>) -> CallToolResult {
        if replies.len() == 1 {
            return replies
                .into_iter()
                .next()
                .map_or_else(|| CallToolResult::success(Vec::new()), Self::into_result);
        }

        let texts: Vec<String> = replies
            .iter()
            .flat_map(|reply| &reply.contents)
            .filter_map(|content| content.as_text().map(|text| text.text.clone()))
            .collect();

        CallToolResult::success(vec![ContentBlock::text(texts.join("\n\n"))])
    }

    pub fn into_result(self) -> CallToolResult {
        if self.is_error {
            CallToolResult::error(self.contents)
        } else {
            CallToolResult::success(self.contents)
        }
    }
}
