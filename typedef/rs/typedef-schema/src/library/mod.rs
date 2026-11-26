mod link;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) use link::ImportLink;

use crate::error::DefinitionError;
use crate::model::{Import, Schema};
use crate::names::Name;
use crate::versions::{Version, VersionHistory, VersionedDefinition, VersionsError};

/// The schema folders imports resolve in: `<root>/<name>/<M.m>.schema` of the first root with a folder `name`. Loads
/// each folder once, with its fingerprints checked.
#[derive(Debug, Default)]
pub struct SchemaLibrary {
    roots: Vec<PathBuf>,
    histories: HashMap<PathBuf, VersionHistory<Schema>>,
    resolution_stack: Vec<PathBuf>,
}

impl SchemaLibrary {
    #[must_use]
    pub fn new(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            roots: roots.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Loads and checks the versions in `folder`, resolving their imports in this library.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid files, versions, imports or recorded fingerprints.
    pub fn load<D: VersionedDefinition>(
        &mut self,
        folder: &Path,
    ) -> Result<VersionHistory<D>, VersionsError> {
        VersionHistory::load_in(folder, self)
    }

    /// [`VersionHistory::release`], resolving imports in this library.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid folder or failed fingerprint update.
    pub fn release<D: VersionedDefinition>(
        &mut self,
        folder: &Path,
    ) -> Result<Vec<Version>, VersionsError> {
        VersionHistory::<D>::release_in(folder, self)
    }

    /// Builds the versions of `sources` in memory, resolving imports in this library.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid source or a minor that changes an existing layout.
    pub fn read_sources<D: VersionedDefinition>(
        &mut self,
        name: &str,
        sources: &[(Version, &str)],
    ) -> Result<VersionHistory<D>, VersionsError> {
        VersionHistory::of_sources_in(name, sources, self)
    }

    /// The imported schema version, with its own imports linked: `use source_map 1.0;` reads the folder
    /// `source-map`.
    ///
    /// # Errors
    ///
    /// Returns an error for a schema missing from every root, an unknown version, an invalid folder, or a circular
    /// import.
    pub fn resolve(&mut self, import: &Import) -> Result<Schema, DefinitionError> {
        let error = |message: String| DefinitionError::new(import.span, message);
        let folder_name = Name::of_snake(&import.name).to_kebab();
        let Some(folder) = self
            .roots
            .iter()
            .map(|root| root.join(&folder_name))
            .find(|folder| folder.is_dir())
        else {
            return Err(error(format!(
                "no schema folder `{folder_name}` in {}",
                self.describe_roots()
            )));
        };

        if !self.histories.contains_key(&folder) {
            if self.resolution_stack.contains(&folder) {
                return Err(error(format!(
                    "`{}` is part of a circular import",
                    import.name
                )));
            }

            self.resolution_stack.push(folder.clone());

            let history = VersionHistory::load_in(&folder, self);

            self.resolution_stack.pop();
            self.histories.insert(
                folder.clone(),
                history
                    .map_err(|cause| error(format!("can't import `{}`: {cause}", import.name)))?,
            );
        }

        self.histories[&folder]
            .all()
            .iter()
            .find(|version| version.version == import.version)
            .map(|version| version.definition.clone())
            .ok_or_else(|| {
                error(format!(
                    "`{}` has no version {}",
                    import.name, import.version
                ))
            })
    }

    /// The folders of the schemas the library loaded for imports.
    pub fn folders(&self) -> impl Iterator<Item = &Path> {
        self.histories.keys().map(PathBuf::as_path)
    }

    fn describe_roots(&self) -> String {
        if self.roots.is_empty() {
            return "an empty schema library".to_owned();
        }

        let roots: Vec<String> = self
            .roots
            .iter()
            .map(|root| format!("`{}`", root.display()))
            .collect();

        roots.join(", ")
    }
}
