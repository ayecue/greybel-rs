use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{BuildMode, Project};
use schemars::JsonSchema;
use serde::Deserialize;

use super::RequestError;

/// Transpiled-code output mode.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OutputMode {
    Default,
    Uglify,
    Beautify,
}

impl From<OutputMode> for BuildMode {
    fn from(mode: OutputMode) -> Self {
        match mode {
            OutputMode::Default => Self::Default,
            OutputMode::Uglify => Self::Uglify,
            OutputMode::Beautify => Self::Beautify,
        }
    }
}

/// The project a request's file belongs to, with the request's settings applied.
#[derive(Clone)]
pub(crate) struct RequestProject(Project);

impl RequestProject {
    /// The project of the nearest `greybel.json` at or above the folder of `uri`, else the default one, with
    /// `profile` applied.
    pub fn open(uri: &Uri, profile: Option<&str>) -> Result<Self, RequestError> {
        let project = Project::discover(uri, FsProvider::text)
            .and_then(|project| project.with_profile(profile))?;

        Ok(Self(project))
    }

    /// The base folder of code and files without `greybel.json`: the server's working directory.
    pub fn current_folder() -> Uri {
        FsProvider::uri(Path::new("."))
    }

    /// Replaces the build mode when `mode` is given.
    pub fn set_output_mode(&mut self, mode: Option<OutputMode>) {
        if let Some(mode) = mode {
            self.0.manifest.build.mode = mode.into();
        }
    }

    /// Replaces the run's seed and `params` when given.
    pub fn set_run(&mut self, seed: Option<String>, params: Option<Vec<String>>) {
        let run = &mut self.0.manifest.run;

        if let Some(seed) = seed {
            run.seed = seed;
        }

        if let Some(params) = params {
            run.params = params;
        }
    }

    /// The `#envar` values of builds, read from the project's variable files.
    pub fn build_variables(&self) -> BTreeMap<String, String> {
        self.0.read_variables(
            &Self::current_folder(),
            &self.0.manifest.build.variables,
            FsProvider::text,
        )
    }

    /// The `#envar` values of runs, read from the project's variable files.
    pub fn run_variables(&self) -> BTreeMap<String, String> {
        self.0.read_variables(
            &Self::current_folder(),
            &self.0.manifest.run.variables,
            FsProvider::text,
        )
    }
}

impl Deref for RequestProject {
    type Target = Project;

    fn deref(&self) -> &Project {
        &self.0
    }
}

impl DerefMut for RequestProject {
    fn deref_mut(&mut self) -> &mut Project {
        &mut self.0
    }
}
