//! The MCP server: its options and the routers of its tools.

mod program;
mod request;
mod tools;

use std::rc::Rc;
use std::sync::Arc;

use greybel_builder::protocol::BuildFailure;
use greybel_builder_client::{BuilderClient, DeployReport};
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Place;
pub use program::RuntimeEnvironment;
use request::RequestError;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{
    ErrorData, GetSkillRequestParams, GetSkillResult, Implementation, ListResourcesResult,
    ListSkillsResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, tool_handler};
use tools::SessionTable;
pub use tools::{ReleaseCheck, ReleaseStatus};

use crate::skills::SkillLibrary;

const INSTRUCTIONS: &str = "Tools for GreyScript, the language of the game Grey Hack, and MiniScript, which it extends: \
look up the API (api_search, api_reference) and the scripting guide with Greybel's syntax features (guide_search, \
guide_read), check code for errors (check) and fix them (quick_fixes, apply_fix), navigate a project's code by symbol \
name (document_symbols, find_symbol, find_references, describe, call_hierarchy), rename symbols (rename), transform \
code (transform), build projects with what they import (build) and translate lines of built files back to their source \
(source_position), run programs in a simulated Grey Hack world (run, \
run_tests for several cases, run_programs for programs that share a world), debug them at breakpoints (debug), drive \
programs interactively in sessions that answer input as it is asked for, pause, step and evaluate code (session_start \
with kind run, debug or repl, then session_input, session_wait, session_evaluate and session_end), look at the simulated world's networks and computers (world) \
and read Grey Hack's setup for Greybel (game_setup_status). In the simulated world, `get_shell(\"root\", \"test\")` is \
the local root shell. Workflows for these tools are skills, readable as resources: greyscript-coder (writing code), \
greyscript-reviewer (reviewing), greyscript-qa (testing and debugging), greyscript-architect (project structure and \
builds), greyhack-assistant (answering questions about the player's game by running code in it, and game setup) and greyhack-qa (testing in the game), each at \
`skill://<name>/SKILL.md`.";

/// Configuration for Grey Hack message-hook access and the simulated world of runs.
#[derive(Debug, Clone)]
pub struct ServerOptions {
    /// Enables game execution and file-import tools through the message hook.
    pub allow_game: bool,
    /// Game message-hook port.
    pub port: u16,
    /// Where runs start their runtime and in which world.
    pub runtime: RuntimeEnvironment,
    /// Newest release of the serving program, for `update_check`; without it, the tool is not offered.
    pub release_check: Option<Arc<dyn ReleaseCheck>>,
}

/// MCP tool server for one client configuration.
#[derive(Clone)]
pub struct Server {
    options: ServerOptions,
    runtime: Rc<RuntimeEnvironment>,
    sessions: SessionTable,
    tool_router: ToolRouter<Self>,
}

impl Server {
    /// Creates a server with all tools; game tools are included only when allowed by `options`.
    #[must_use]
    pub fn new(options: ServerOptions) -> Self {
        let mut tool_router = Self::api_router()
            + Self::check_router()
            + Self::code_router()
            + Self::transform_router()
            + Self::build_router()
            + Self::source_position_router()
            + Self::run_router()
            + Self::debug_router()
            + Self::session_router()
            + Self::guide_router()
            + Self::world_router()
            + Self::setup_status_router();

        if options.allow_game {
            tool_router += Self::import_router();
            tool_router += Self::game_setup_router();
        }

        if options.release_check.is_some() {
            tool_router += Self::update_router();
        }

        Self {
            runtime: Rc::new(options.runtime.clone()),
            options,
            sessions: SessionTable::default(),
            tool_router,
        }
    }

    /// Has the daemon start a builder that reads the files of the project in `root` and reports deployments to
    /// `report`.
    async fn start_builder(
        &self,
        root: Uri,
        report: Rc<dyn DeployReport>,
    ) -> Result<BuilderClient, BuildFailure> {
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([root]));

        BuilderClient::start(&self.runtime.launcher, documents, report)
            .await
            .map_err(|error| BuildFailure::Unreachable {
                message: error.to_string(),
            })
    }

    /// Where a program runs: in the game for `in_game`, which needs game access, else in the simulated world.
    fn place(&self, in_game: bool) -> Result<Place, RequestError> {
        if !in_game {
            return Ok(Place::Simulation);
        }

        if !self.options.allow_game {
            return Err(RequestError::GameAccess);
        }

        Ok(Place::Game {
            port: self.options.port,
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_skills()
            .build();

        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("greybel", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        Ok(ListSkillsResult::with_all_items(SkillLibrary::mcp_skills()))
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        SkillLibrary::mcp_skills()
            .into_iter()
            .find(|skill| skill.uri == request.uri)
            .map(GetSkillResult::new)
            .ok_or_else(|| {
                ErrorData::invalid_params(format!("unknown skill {}", request.uri), None)
            })
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(
            SkillLibrary::manifest_resources(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        SkillLibrary::read(&request.uri)
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(request.uri, None))
    }
}
