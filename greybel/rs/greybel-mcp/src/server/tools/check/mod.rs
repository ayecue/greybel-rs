//! Implements `check` using the language server's syntax and type-analysis diagnostics.

mod diagnosis;

use diagnosis::{Diagnosis, Problem};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{RequestError, Source, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error(transparent)]
    Request(#[from] RequestError),
}

into_tool_contents!(CheckError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckRequest {
    /// GreyScript source with imports resolved from the current folder.
    pub code: Option<String>,
    /// GreyScript file path; imported files are checked too.
    pub path: Option<String>,
}

#[tool_router(router = check_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Checks GreyScript code or a file and its imports for syntax errors and type-analyzer diagnostics, as in the language server."
    )]
    async fn check(
        &self,
        Parameters(params): Parameters<CheckRequest>,
    ) -> Result<String, CheckError> {
        let problems = Diagnosis::new(Source::of(params.code, params.path)?)?.problems();

        if problems.is_empty() {
            return Ok("No problems found.".to_owned());
        }

        Ok(problems
            .iter()
            .map(Problem::text)
            .collect::<Vec<_>>()
            .join("\n"))
    }
}
