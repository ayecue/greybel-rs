//! Implements `repl_start`, `repl_evaluate` and `repl_end`: GreyScript sessions in the simulated world that retain
//! their variables between evaluations.

mod session;

use std::collections::BTreeMap;

use greybel_documents_fs_provider::FsProvider;
use greybel_project::Place;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
pub use session::ReplTable;

use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{RequestError, RequestProject, Source, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum ReplError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{0}")]
    Session(String),
}

into_tool_contents!(ReplError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReplStartRequest {
    /// GreyScript code run first, such as `import_code` lines and definitions, with imports resolved from the
    /// current folder.
    pub code: Option<String>,
    /// Path of a GreyScript file run first; the session continues at its end.
    pub path: Option<String>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Simulated-world seed text; defaults to the project setting, `test`.
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Seconds the first code may run: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReplEvaluateRequest {
    /// Session id from repl_start.
    pub session: u32,
    /// GreyScript statements or an expression; variables and functions persist between evaluations.
    pub code: String,
    /// Input lines for `user_input` calls of this code.
    #[serde(default)]
    pub input: Vec<String>,
    /// Seconds the code may run before the session is ended: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReplEndRequest {
    /// Session id from repl_start.
    pub session: u32,
}

#[tool_router(router = repl_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Starts a GreyScript REPL session in the simulated Grey Hack world: runs `code` or a file first, then waits for repl_evaluate calls, whose variables and functions persist. Returns the session id and the terminal text so far. End it with repl_end."
    )]
    async fn repl_start(
        &self,
        Parameters(params): Parameters<ReplStartRequest>,
    ) -> Result<String, ReplError> {
        let source = match (params.code, params.path) {
            (None, None) => Source::Code(String::new()),
            (code, path) => Source::of(code, path)?,
        };
        let (entry, mut memory) = source.documents();
        let code = match memory.get(&entry) {
            Some(code) => code.clone(),
            None => FsProvider::text(&entry).unwrap_or_default(),
        };

        memory.insert(entry.clone(), format!("{code}\ndebugger"));

        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;

        project.set_run(params.seed, params.params);

        let program = Program::new(
            &project,
            (entry, memory),
            Place::Simulation,
            params.variables,
            Vec::new(),
            true,
        );
        let (id, text) = self
            .repl
            .start(
                program,
                &self.options.world,
                Program::timeout_of(params.timeout_seconds),
            )
            .await
            .map_err(ReplError::Session)?;

        Ok(format!("Session {id} started.\n\nTerminal:\n{text}"))
    }

    #[tool(
        description = "Evaluates GreyScript code in a REPL session: statements run and an expression's value is returned, with what the code printed. Variables and functions persist for later evaluations."
    )]
    async fn repl_evaluate(
        &self,
        Parameters(params): Parameters<ReplEvaluateRequest>,
    ) -> Result<String, ReplError> {
        self.repl
            .evaluate(
                params.session,
                params.code,
                params.input,
                Program::timeout_of(params.timeout_seconds),
            )
            .await
            .map_err(ReplError::Session)
    }

    #[tool(description = "Ends a REPL session and returns its terminal text.")]
    async fn repl_end(
        &self,
        Parameters(params): Parameters<ReplEndRequest>,
    ) -> Result<String, ReplError> {
        self.repl
            .end(params.session)
            .await
            .map_err(ReplError::Session)
    }
}
