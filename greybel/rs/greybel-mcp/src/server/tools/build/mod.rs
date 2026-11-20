//! Implements `build` for a file and its imports in the game's execution format.

mod output;

use std::path::Path;

use greybel_builder::protocol::BuildFailure;
use greybel_documents_fs_provider::FsProvider;
use output::{BuildOutput, WriteError};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, OutputMode, RequestError, RequestProject, Source, into_tool_contents,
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
    /// Entry file path.
    pub path: String,
    /// Output mode: `default`, `uglify`, or `beautify`; defaults to the project's `greybel.json`.
    pub mode: Option<OutputMode>,
    /// In-game build folder; defaults to the project setting, `/root/`.
    pub ingame_directory: Option<String>,
    /// Includes installer scripts that recreate the build in-game; defaults to the project setting, enabled.
    pub installer: Option<bool>,
    /// Output folder for built files; when omitted, returns their source instead.
    pub output: Option<String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

#[tool_router(router = build_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Builds a GreyScript file and its imports for Grey Hack with the project's `greybel.json` settings and optional installer scripts. Writes files to an output folder or returns their code, warning about files longer than the 160,000 characters Grey Hack saves per file."
    )]
    async fn build(
        &self,
        Parameters(params): Parameters<BuildRequest>,
    ) -> Result<String, BuildError> {
        let entry = Source::file_uri(&params.path)?;
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;

        project.set_output_mode(params.mode);

        let build = &mut project.manifest.build;

        if let Some(directory) = params.ingame_directory {
            build.ingame_directory = directory;
        }

        if let Some(installer) = params.installer {
            build.installer.active = installer;
        }

        let message = project.build(&[entry], project.build_variables(), None);
        let result = greybel_builder::build(&message, FsProvider::new, &())
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let output = BuildOutput {
            files: result.files.iter().chain(&result.installer).collect(),
        };

        let text = match params.output {
            Some(folder) => output.write_to(Path::new(&folder))?,
            None => output.code(),
        };

        Ok(format!("{}{text}", output.size_warnings()))
    }
}
