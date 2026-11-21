use std::collections::BTreeMap;
use std::time::Duration;

use schemars::JsonSchema;
use serde::Deserialize;

use super::SessionError;
use crate::server::program::Program;
use crate::server::request::{BreakpointRequest, KeyInput, OptionalText, ProgramSelection};

/// How a session runs its program.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SessionKindRequest {
    /// Runs the program; each `user_input` waits for session_input.
    #[default]
    Run,
    /// Runs it with the debugger: it stops at `breakpoints` and `debugger` statements, and can be paused, stepped
    /// and inspected.
    Debug,
    /// Runs the code to its end and stops there; session_evaluate then runs code in that state.
    Repl,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionStartRequest {
    /// `run` (default), `debug` or `repl`.
    #[serde(default)]
    pub kind: SessionKindRequest,
    /// The program: `code`, `path`, or `project` with `entry`. A `repl` session may have none.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// With `project` and no `entry`: starts one session for each of the project's `entries`, in one group.
    #[serde(default)]
    pub all_entries: bool,
    /// Name of a group of sessions to coordinate: session_wait, session_pause, session_end and session_list take
    /// it. With `all_entries`, defaults to the project folder's name.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
    /// Runs in Grey Hack single-player instead of the simulated world when the server permits game access.
    #[serde(default)]
    pub in_game: bool,
    /// Prompts the user of the MCP client for input the program waits for, through the client's elicitation dialog,
    /// instead of returning the prompt; used when the client supports elicitation.
    #[serde(default)]
    pub prompt_user: bool,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Input lines read before the session waits for more.
    #[serde(default)]
    pub input: Vec<String>,
    /// Timed key presses for `poll_input` and any-key `user_input`, as for `run`.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// Where a `debug` session stops; a breakpoint without `path` is in the session's program file. It also stops
    /// at `debugger` statements.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop of a `debug` session, such as `count + 1`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Simulated-world seed text; defaults to the project setting, `test`. Sessions and runs of one seed share its
    /// world.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// Seconds to let the program run before replying, unless it stops, waits for input or ends first: default 3,
    /// maximum 120.
    pub wait_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionInputRequest {
    /// Session id from session_start.
    pub session: u32,
    /// A line for a waiting `user_input`, or for the next one; an empty string presses Enter alone.
    pub line: Option<String>,
    /// A key press for a waiting any-key `user_input`, or for the next `poll_input`: a character such as `w`, or a
    /// name such as `UpArrow`, `Space`, `Enter`, `Escape` or `F1`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub key: Option<String>,
    /// Seconds to let the program run afterwards before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
}

/// Sessions a request is for: one `session`, or every session of a `group`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionSelection {
    /// Session id from session_start.
    pub session: Option<u32>,
    /// Group name from session_start, for all of its sessions.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWaitRequest {
    /// The sessions to wait for: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
    /// Waits until one of the sessions printed this text since its previous reply, or one of them ended, instead of
    /// until one of them stops or waits for input; such as `listening` for a server that is ready.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub until_output: Option<String>,
    /// Seconds to wait at most: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionSelectionRequest {
    /// The sessions: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
    /// Seconds to let the programs run afterwards before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWaitSecondsRequest {
    /// Session id from session_start.
    pub session: u32,
    /// Seconds to let the program run before replying, unless it stops, waits for input or ends first: default 3,
    /// maximum 120.
    pub wait_seconds: Option<f64>,
}

/// How far a step goes.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StepRequest {
    /// To the next statement of this function or its caller.
    Over,
    /// Into the function the statement calls.
    Into,
    /// Out to the caller.
    Out,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionStepRequest {
    /// Session id from session_start.
    pub session: u32,
    /// `over` (default), `into` or `out`.
    pub step: Option<StepRequest>,
    /// Seconds to let the program run before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionEvaluateRequest {
    /// Session id from session_start.
    pub session: u32,
    /// GreyScript statements or an expression, run where the program is stopped; a final expression's value is
    /// returned. Variables and functions persist.
    pub code: String,
    /// Input lines for `user_input` calls of this code.
    #[serde(default)]
    pub input: Vec<String>,
    /// Seconds the code may run before the session is ended: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionBreakpointsRequest {
    /// Session id from session_start.
    pub session: u32,
    /// The session's breakpoints, replacing the previous ones; empty removes them all.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionScreenRequest {
    /// Session id from session_start.
    pub session: u32,
    /// Adds each line's styles and layout notes, as `run`'s `report`.
    #[serde(default)]
    pub report: bool,
    /// Adds a PNG image of the terminal window, as `run`'s `screenshot`.
    #[serde(default)]
    pub screenshot: bool,
    /// Terminal window width in pixels for `report` and `screenshot`: default 1000, from 100 to 4000.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels for `report` and `screenshot`: default 600, from 100 to 4000.
    pub window_height: Option<u16>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionEndRequest {
    /// The sessions to end: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionListRequest {
    /// Lists only the sessions of this group.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
}

/// The wait of a request's `wait_seconds`: 3 seconds by default, at most [`Program::MAX_TIMEOUT`].
pub struct SessionWait;

impl SessionWait {
    const DEFAULT: Duration = Duration::from_secs(3);

    pub fn of(seconds: Option<f64>) -> Duration {
        seconds
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .map_or(Self::DEFAULT, Duration::from_secs_f64)
            .min(Program::MAX_TIMEOUT)
    }
}

impl SessionSelection {
    /// The ids of the selected sessions, from `members` for a group.
    pub fn ids(&self, members: impl FnOnce(&str) -> Vec<u32>) -> Result<Vec<u32>, SessionError> {
        match (self.session, &self.group) {
            (Some(id), None) => Ok(vec![id]),
            (None, Some(group)) => {
                let ids = members(group);

                if ids.is_empty() {
                    Err(SessionError::Session(format!(
                        "The group `{group}` has no sessions; session_list shows the sessions."
                    )))
                } else {
                    Ok(ids)
                }
            }
            _ => Err(SessionError::Session(
                "Provide exactly one of `session` and `group`.".to_owned(),
            )),
        }
    }
}
