mod output;

use std::path::Path;
use std::rc::Rc;

use greybel_builder::SourceMapIndex;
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
pub struct BuildSplitRequest {
    /// Enables or disables splitting, overriding `build.split.active`.
    pub active: bool,
    /// Maximum UTF-16 characters per output part, from 1,000 to 160,000; defaults to `build.split.maxChars`.
    #[serde(rename = "maxChars")]
    pub max_chars: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuildRequest {
    /// What to build: a file at `path`, or a `project`'s `entry`, or with no `entry` all of its `entries`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Output mode: `Default`, `Uglify`, or `Beautify`, as `build.mode` in `greybel.json`; defaults to the project's.
    pub mode: Option<OutputMode>,
    /// In-game build folder; defaults to the project setting, `/root/`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ingame_directory: Option<String>,
    /// Includes installer scripts that recreate the build in-game; defaults to the project setting, enabled.
    pub installer: Option<bool>,
    /// Split output settings, overriding `build.split` from `greybel.json`; also works for a single file without a
    /// project.
    pub split: Option<BuildSplitRequest>,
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
        description = "Builds a GreyScript file, or a project's entries, and their imports for Grey Hack with the project's `greybel.json` settings and optional installer scripts. `split` overrides `build.split`, including for a single file without `greybel.json`. Writes files to an output folder or returns their code, with each output file's Grey Hack character count against the 160,000-character file limit and warnings for files over it."
    )]
    async fn build(
        &self,
        Parameters(params): Parameters<BuildRequest>,
    ) -> Result<String, BuildError> {
        let entries = params.source.into_files()?;
        let mut project = RequestProject::open(&entries[0], params.profile.as_deref())?;

        project.set_output_mode(params.mode);

        let build = &mut project.manifest.build;

        if let Some(directory) = params.ingame_directory {
            build.ingame_directory = directory;
        }

        if let Some(installer) = params.installer {
            build.installer.active = installer;
        }

        if let Some(split) = params.split {
            build.split.active = split.active;

            if let Some(max_chars) = split.max_chars {
                build.split.max_chars = max_chars;
            }
        }

        let message = project.build(&entries, None);
        let builder = self
            .start_builder(project.folder.clone(), Rc::new(()))
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let result = builder
            .build(&message)
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let ingame_directory = result.source_map_index.as_ref().map_or_else(
            || project.manifest.build.ingame_directory.clone(),
            |file| {
                SourceMapIndex::decode_output_file(file)
                    .expect("the builder writes a valid source map index")
                    .ingame_directory
            },
        );
        let output = BuildOutput {
            files: result.files.iter().chain(&result.installer).collect(),
            source_map_index: result.source_map_index.as_ref(),
            size_violations: result.oversized_files.as_deref().unwrap_or_default(),
            ingame_directory,
            has_auto_compile: project.manifest.build.auto_compile,
        };

        let text = match params.output {
            Some(folder) => output.write_to(Path::new(&folder))?,
            None => output.code(),
        };

        Ok(format!(
            "{}{}{text}",
            output.size_warnings(),
            output.destination_note()
        ))
    }
}
