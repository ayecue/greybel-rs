//! Implements `build` for a file and its imports in the game's execution format.

mod output;

use std::path::Path;
use std::rc::Rc;

use greybel_builder::protocol::BuildFailure;
use output::{BuildOutput, WriteError};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, OptionalText, OutputMode, ProgramSelection, RequestError, RequestProject,
    into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum BuildError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", BuildFailureText(failure))]
    Build { failure: BuildFailure },
    #[error("{0}")]
    Write(#[from] WriteError),
}

into_tool_contents!(BuildError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuildRequest {
    /// What to build: a file at `path`, or a `project`'s `entry`, or with no `entry` all of its `entries`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Output mode: `default`, `uglify`, or `beautify`; defaults to the project's `greybel.json`.
    pub mode: Option<OutputMode>,
    /// In-game build folder; defaults to the project setting, `/root/`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ingame_directory: Option<String>,
    /// Includes installer scripts that recreate the build in-game; defaults to the project setting, enabled.
    pub installer: Option<bool>,
    /// Output folder for built files and `.greybel-source-maps.json`, which source_position reads; when omitted,
    /// returns their source instead.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub output: Option<String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

#[tool_router(router = build_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Builds a GreyScript file, or a project's entries, and their imports for Grey Hack with the project's `greybel.json` settings and optional installer scripts. Writes files to an output folder or returns their code, warning about files longer than the 160,000 characters Grey Hack saves per file."
    )]
    async fn build(
        &self,
        Parameters(params): Parameters<BuildRequest>,
    ) -> Result<String, BuildError> {
        let entries = params.source.files()?;
        let mut project = RequestProject::open(&entries[0], params.profile.as_deref())?;

        project.set_output_mode(params.mode);

        let build = &mut project.manifest.build;

        if let Some(directory) = params.ingame_directory {
            build.ingame_directory = directory;
        }

        if let Some(installer) = params.installer {
            build.installer.active = installer;
        }

        let message = project.build(&entries, project.build_variables(), None);
        let builder = self
            .start_builder(project.folder(), Rc::new(()))
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let result = builder
            .build(&message)
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let output = BuildOutput {
            files: result.files.iter().chain(&result.installer).collect(),
            source_map_index: result.source_map_index.as_ref(),
            size_violations: result.oversized_files.as_deref().unwrap_or_default(),
        };

        let text = match params.output {
            Some(folder) => output.write_to(Path::new(&folder))?,
            None => output.code(),
        };

        Ok(format!("{}{text}", output.size_warnings()))
    }
}
