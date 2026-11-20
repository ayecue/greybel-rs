//! The MCP server: its options and the routers of its tools.

mod program;
mod request;
mod tools;

use std::sync::Arc;

use greybel_runtime_world::WorldSource;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool_handler};
use tools::ReplTable;
pub use tools::{ReleaseCheck, ReleaseStatus};

const INSTRUCTIONS: &str = "Tools for GreyScript, the language of the game Grey Hack, and MiniScript, which it extends: \
look up the API (api_search, api_reference) and the scripting guide with Greybel's syntax features (guide_search, \
guide_read), check code for errors (check) and fix them (quick_fixes, apply_fix), navigate a project's code by symbol \
name (document_symbols, find_symbol, find_references, describe, call_hierarchy), rename symbols (rename), transform \
code (transform), build projects with what they import (build), run programs in a simulated Grey Hack world (run, \
run_tests for several cases, run_programs for programs that share a world), debug them at breakpoints (debug), try \
code in sessions (repl_start, repl_evaluate, repl_end), look at the simulated world's networks and computers (world) \
and read Grey Hack's setup for Greybel (game_setup_status). In the simulated world, `get_shell(\"root\", \"test\")` is \
the local root shell.";

/// Configuration for Grey Hack message-hook access and the simulated world of runs.
#[derive(Debug, Clone)]
pub struct ServerOptions {
    /// Enables game execution and file-import tools through the message hook.
    pub allow_game: bool,
    /// Game message-hook port.
    pub port: u16,
    /// Source of the simulated world used by runs.
    pub world: WorldSource,
    /// Newest release of the serving program, for `update_check`; without it, the tool is not offered.
    pub release_check: Option<Arc<dyn ReleaseCheck>>,
}

/// MCP tool server for one client configuration.
#[derive(Clone)]
pub struct Server {
    options: ServerOptions,
    repl: ReplTable,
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
            + Self::run_router()
            + Self::debug_router()
            + Self::repl_router()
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
            options,
            repl: ReplTable::default(),
            tool_router,
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("greybel", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}
