//! Implements `world`: describes the simulated world, its networks and computers, by running a GreyScript program
//! that reads them through the game's API and Greybel's `get_greybel_util`.

use std::collections::BTreeMap;

use greybel_project::Place;
use greybel_runtime::protocol::{Exit, LaunchFailure};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{
    LaunchFailureText, OptionalText, RequestError, RequestProject, SourceDocument,
    into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum WorldError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error("`lan_ip` needs `ip`, the public address of its network.")]
    MissingNetwork,
}

into_tool_contents!(WorldError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorldRequest {
    /// Simulated-world seed text; defaults to the project setting of the current folder, `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Public IP of a network to describe: its router, firewall rules, ports with their services and versions,
    /// and devices. Without it, the world's overview: the player's computer and the first networks.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ip: Option<String>,
    /// LAN IP of a computer in the network `ip` to describe: its users, ports, processes and files.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub lan_ip: Option<String>,
    /// Maximum number of networks or files to list: default 30, range 1–500.
    pub limit: Option<u32>,
}

impl WorldRequest {
    const DEFAULT_LIMIT: u32 = 30;
    const INSPECTOR: &str = include_str!("inspector.src");
    const MAX_LIMIT: u32 = 500;
}

#[tool_router(router = world_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Describes the simulated Grey Hack world that `run` uses for a seed: without `ip`, the player's computer and the networks generated so far (as in Grey Hack, every valid public IP has a network, generated when first reached) with their open ports and services; with `ip`, that network's router, firewall rules, ports with their service versions and LAN devices; with `ip` and `lan_ip`, that computer's users, ports, processes and files. Use it to find targets and check what a script changed."
    )]
    async fn world(
        &self,
        Parameters(params): Parameters<WorldRequest>,
    ) -> Result<String, WorldError> {
        let mode = match (&params.ip, &params.lan_ip) {
            (None, None) => "overview",
            (Some(_), None) => "network",
            (Some(_), Some(_)) => "computer",
            (None, Some(_)) => return Err(WorldError::MissingNetwork),
        };
        let limit = params
            .limit
            .unwrap_or(WorldRequest::DEFAULT_LIMIT)
            .clamp(1, WorldRequest::MAX_LIMIT);
        let source = SourceDocument::Code(WorldRequest::INSPECTOR.to_owned()).documents();
        let mut project = RequestProject::open(&source.0, None)?;

        project.set_run(
            params.seed,
            Some(vec![
                mode.to_owned(),
                params.ip.unwrap_or_default(),
                params.lan_ip.unwrap_or_default(),
                limit.to_string(),
            ]),
        );

        let program = Program::new(
            &project,
            source,
            Place::Simulation,
            BTreeMap::default(),
            Vec::new(),
            false,
        );
        let timeout = Program::MAX_TIMEOUT;
        let outcome = program.run(&self.runtime, timeout).await;

        let summary = outcome
            .summary(timeout)
            .map_err(|failure| WorldError::Launch {
                failure: failure.clone(),
            })?;

        match outcome.exit {
            Ok(Exit::Completion) => Ok(outcome.screen),
            _ => Ok(format!("{summary}\n\n{}", outcome.screen)),
        }
    }
}
