use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, LaunchFailure};
use greybel_runtime_client::{RuntimeWorld, WorldService, WorldServiceFailure, WorldSize};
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
    #[error(transparent)]
    Service(#[from] WorldServiceFailure),
    #[error("saved worlds are unavailable for an explicitly addressed or private world")]
    Unavailable,
}

into_tool_contents!(WorldError);

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum WorldAction {
    #[default]
    Inspect,
    List,
    Delete,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorldRequest {
    /// `inspect` describes a world, `list` lists saved worlds, and `delete` deletes a seed's saved world.
    #[serde(default)]
    pub action: WorldAction,
    /// Simulated-world seed text; defaults to the current folder's project `run.seed`, or `test` when no project
    /// contains the current folder.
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
    /// Folder or file to list, to a depth of three folders: on the computer `ip` and `lan_ip` name, else on the
    /// player's computer, such as the folder a program wrote to or an asset folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// For `delete`, stops the seed's running world server first, interrupting programs running in it.
    #[serde(default)]
    pub stop: bool,
}

impl WorldRequest {
    const DEFAULT_LIMIT: u32 = 30;
    const INSPECTOR: &str = include_str!("inspector.src");
    const MAX_LIMIT: u32 = 500;
}

#[tool_router(router = world_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "With the default `action: \"inspect\"`, describes the simulated Grey Hack world that `run` uses for a seed: without `ip`, the player's computer and the networks generated so far (as in Grey Hack, every valid public IP has a network, generated when first reached) with their open ports and services; with `ip`, that network's router, firewall rules, ports with their service versions and LAN devices; with `ip` and `lan_ip`, that computer's users, ports, processes and files. `path` lists the files below a folder instead, on that computer or else on the player's. Use it to find targets and check what a script changed. Without `seed`, it uses the current folder's project `run.seed`, or `test` when there is no project; the overview's `Seed` value is the game's numeric seed derived from that text. `action: \"list\"` lists saved worlds and running servers. `action: \"delete\"` deletes `seed`; a running server is refused unless `stop: true`, which interrupts its programs."
    )]
    async fn world(
        &self,
        Parameters(params): Parameters<WorldRequest>,
    ) -> Result<String, WorldError> {
        match params.action {
            WorldAction::Inspect => {}
            WorldAction::List => return self.list_worlds().await,
            WorldAction::Delete => return self.delete_world(params).await,
        }

        let mode = match (&params.ip, &params.lan_ip) {
            (None, None) if params.path.is_some() => "files",
            (None, None) => "overview",
            (Some(_), None) => "network",
            (Some(_), Some(_)) => "computer",
            (None, Some(_)) => return Err(WorldError::MissingNetwork),
        };
        let limit = params
            .limit
            .unwrap_or(WorldRequest::DEFAULT_LIMIT)
            .clamp(1, WorldRequest::MAX_LIMIT);
        let source = SourceDocument::Code(WorldRequest::INSPECTOR.to_owned()).into_documents();
        let mut project = RequestProject::open(&source.0, None)?;

        project.set_run(
            params.seed,
            Some(vec![
                mode.to_owned(),
                params.ip.unwrap_or_default(),
                params.lan_ip.unwrap_or_default(),
                limit.to_string(),
                params.path.unwrap_or_default(),
            ]),
        );

        let program = Program::new(
            &project,
            source,
            LaunchTarget::Simulation,
            BTreeMap::default(),
            Vec::new(),
            false,
        );
        let timeout = Program::MAX_TIMEOUT;
        let outcome = program.run(&self.runtime, timeout).await;

        let summary = outcome
            .format_summary(timeout)
            .map_err(|failure| WorldError::Launch {
                failure: failure.clone(),
            })?;

        match outcome.exit {
            Ok(Exit::Completion) => Ok(outcome.screen),
            _ => Ok(format!("{summary}\n\n{}", outcome.screen)),
        }
    }

    async fn list_worlds(&self) -> Result<String, WorldError> {
        let descriptions = self.world_service()?.list().await?;
        let mut output = String::from("SEED\tSIZE\tLAST USED\tRUNNING\tFILE\n");

        for description in descriptions {
            let entry = description.entry;

            writeln!(
                output,
                "{}\t{}\t{}\t{}\t{}",
                entry.seed,
                WorldSize::new(entry.size),
                entry.last_used,
                if description.is_running { "yes" } else { "no" },
                entry.file
            )
            .expect("a string is written");
        }

        Ok(output)
    }

    async fn delete_world(&self, params: WorldRequest) -> Result<String, WorldError> {
        let source = SourceDocument::Code(String::new()).into_documents();
        let mut project = RequestProject::open(&source.0, None)?;

        project.set_run(params.seed, None);

        let seed = project.manifest.run.seed.clone();

        self.world_service()?.delete(&seed, params.stop).await?;

        Ok(format!("The saved world of seed \"{seed}\" was deleted."))
    }

    fn world_service(&self) -> Result<&WorldService, WorldError> {
        match &self.runtime.world {
            RuntimeWorld::Service(world) => Ok(world),
            RuntimeWorld::Private(_) | RuntimeWorld::Address(_) => Err(WorldError::Unavailable),
        }
    }
}
