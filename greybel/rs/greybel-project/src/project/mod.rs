#[cfg(feature = "builder")]
mod builder;
#[cfg(feature = "runtime")]
mod runtime;

use std::collections::BTreeMap;

use greybel_documents::Uri;
#[cfg(feature = "runtime")]
pub use runtime::Place;

use crate::manifest::{Manifest, ProfileError, VariableSettings};

/// A project: the settings of its `greybel.json`, or the defaults without one, its folder, and the `#envar` values of
/// its builds and runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// The folder of `greybel.json`; none without one.
    pub root: Option<Uri>,
    /// The folder relative paths resolve from: `root`, or the options' folder without one.
    pub folder: Uri,
    pub manifest: Manifest,
    pub build_variables: BTreeMap<String, String>,
    pub run_variables: BTreeMap<String, String>,
}

/// How a project is opened: `read` returns a file's text, or none when it doesn't exist.
pub struct OpenOptions<'a, R> {
    /// The folder relative paths resolve from without `greybel.json`.
    pub folder: &'a Uri,
    /// Profile of `greybel.json` to apply.
    pub profile: Option<&'a str>,
    pub read: R,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{uri}: {error}")]
    Invalid {
        uri: String,
        #[source]
        error: typecast_json::Error,
    },
    #[error("{uri}: {error}")]
    Profile {
        uri: String,
        #[source]
        error: ProfileError,
    },
}

impl Project {
    pub const FILE_NAME: &str = "greybel.json";

    #[must_use]
    pub fn locations(uri: &Uri) -> Vec<Uri> {
        let mut locations = Vec::new();
        let mut folder = uri.dirname().ok();

        while let Some(current) = folder {
            if let Ok(location) = current.join_path(&[Self::FILE_NAME]) {
                locations.push(location);
            }

            folder = current.dirname().ok().filter(|parent| *parent != current);
        }

        locations
    }

    /// The project of `document`: the nearest `greybel.json` above it, or the defaults without one, with the
    /// options' profile applied, and the `#envar` values its variable files have now.
    ///
    /// # Errors
    ///
    /// Returns why the `greybel.json` or the profile can't be read.
    pub fn open<R: FnMut(&Uri) -> Option<String>>(
        document: &Uri,
        mut options: OpenOptions<'_, R>,
    ) -> Result<Self, ProjectError> {
        let (root, manifest) = Self::discover(document, &mut options.read)?;
        let mut project = Self::without_variables(root, options.folder, manifest);

        if let Some(name) = options.profile {
            project.manifest =
                project
                    .manifest
                    .with_profile(name)
                    .map_err(|error| ProjectError::Profile {
                        uri: project.location(),
                        error,
                    })?;
        }

        project.build_variables =
            project.read_variables(&project.manifest.build.variables, &mut options.read);
        project.run_variables =
            project.read_variables(&project.manifest.run.variables, &mut options.read);

        Ok(project)
    }

    fn without_variables(root: Option<Uri>, folder: &Uri, manifest: Manifest) -> Self {
        Self {
            folder: root.clone().unwrap_or_else(|| folder.clone()),
            root,
            manifest,
            build_variables: BTreeMap::new(),
            run_variables: BTreeMap::new(),
        }
    }

    fn discover(
        document: &Uri,
        read: &mut impl FnMut(&Uri) -> Option<String>,
    ) -> Result<(Option<Uri>, Manifest), ProjectError> {
        for location in Self::locations(document) {
            let Some(text) = read(&location) else {
                continue;
            };
            let manifest = Manifest::parse(&text).map_err(|error| ProjectError::Invalid {
                uri: location.to_string(),
                error,
            })?;

            manifest
                .validate_profiles()
                .map_err(|error| ProjectError::Profile {
                    uri: location.to_string(),
                    error,
                })?;

            return Ok((location.dirname().ok(), manifest));
        }

        Ok((None, Manifest::default()))
    }

    /// The `#envar` values of `variables`: its files' assignments in order, then its values; later ones win.
    fn read_variables(
        &self,
        variables: &VariableSettings,
        read: &mut impl FnMut(&Uri) -> Option<String>,
    ) -> BTreeMap<String, String> {
        let contents: Vec<Option<String>> = variables
            .files
            .iter()
            .map(|file| self.resolve(file).and_then(|uri| read(&uri)))
            .collect();

        variables.resolve(contents.iter().map(Option::as_deref))
    }

    fn location(&self) -> String {
        self.root
            .as_ref()
            .and_then(|root| root.join_path(&[Self::FILE_NAME]).ok())
            .map_or_else(
                || "the defaults (no greybel.json)".to_owned(),
                |uri| uri.to_string(),
            )
    }

    /// `path` relative to the project's folder.
    #[must_use]
    pub fn resolve(&self, path: &str) -> Option<Uri> {
        self.folder.resolve_path(&[path]).ok()
    }

    /// The folder builds write to.
    #[must_use]
    pub fn output(&self) -> Option<Uri> {
        self.resolve(&self.manifest.build.output)
    }

    #[must_use]
    pub fn entries(&self) -> Vec<Uri> {
        self.manifest
            .entries
            .iter()
            .filter_map(|entry| self.resolve(entry))
            .collect()
    }
}
