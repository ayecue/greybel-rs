mod additions;
mod comparison;
mod error;
mod fingerprint;
mod fingerprints;
mod names;
mod version;

use std::fmt::Debug;
use std::path::{Path, PathBuf};

pub use additions::AdditionTable;
pub use comparison::{ComparisonMode, TypeComparison};
pub use error::{FolderFailure, VersionsError};
pub use fingerprint::TypeFingerprint;
pub use fingerprints::{FingerprintTable, ReleaseFingerprint};
pub use names::NameFingerprint;
pub use version::Version;

use crate::error::DefinitionError;
use crate::library::SchemaLibrary;

/// A definition stored in a folder of `<major>.<minor>.<extension>` files, one per version, such as a `.schema` or a
/// duplex `.protocol`.
pub trait VersionedDefinition: Sized {
    const EXTENSION: &'static str;

    type AdditionTable: Debug + Clone + Default + PartialEq;

    fn parse(source: &str, library: &mut SchemaLibrary) -> Result<Self, DefinitionError>;

    /// Compares `newer`, minor `minor`, with the previous minor `older` and returns the additions of `newer`.
    ///
    /// # Errors
    ///
    /// Returns an error for a change only a new major may make.
    fn compare(
        older: &Self,
        old_additions: &Self::AdditionTable,
        newer: &Self,
        minor: u16,
    ) -> Result<Self::AdditionTable, DefinitionError>;

    fn compute_fingerprint(&self, additions: &Self::AdditionTable) -> u32;

    fn name_fingerprint(&self) -> u32;
}

#[derive(Debug, Clone, PartialEq)]
pub struct DefinitionVersion<D: VersionedDefinition> {
    pub version: Version,
    pub definition: D,
    pub additions: D::AdditionTable,
    pub fingerprint: u32,
    pub name_fingerprint: u32,
}

/// The versions of a definition, sorted by major and minor.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionHistory<D: VersionedDefinition> {
    name: String,
    versions: Vec<DefinitionVersion<D>>,
}

/// The minor versions of one major.
#[derive(Debug, PartialEq)]
pub struct MinorVersionTable<'v, D: VersionedDefinition> {
    versions: &'v [DefinitionVersion<D>],
}

impl<D: VersionedDefinition> Clone for MinorVersionTable<'_, D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: VersionedDefinition> Copy for MinorVersionTable<'_, D> {}

impl<D: VersionedDefinition> VersionHistory<D> {
    /// Loads and validates every definition version in a folder.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid files, versions, or recorded fingerprints.
    pub fn load(folder: &Path) -> Result<Self, VersionsError> {
        Self::load_in(folder, &mut SchemaLibrary::default())
    }

    pub(crate) fn load_in(
        folder: &Path,
        library: &mut SchemaLibrary,
    ) -> Result<Self, VersionsError> {
        let versions = Self::read(folder, library)?;
        let fingerprints = FingerprintTable::read(folder)?;
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let versions = Self::build(folder, &name, versions)?;
        let versions = Self { name, versions };

        versions.validate(folder, &fingerprints, true)?;

        Ok(versions)
    }

    /// Validates a definition folder, records fingerprints for unreleased versions, and returns newly released
    /// versions.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid folder or failed fingerprint update.
    pub fn release(folder: &Path) -> Result<Vec<Version>, VersionsError> {
        Self::release_in(folder, &mut SchemaLibrary::default())
    }

    pub(crate) fn release_in(
        folder: &Path,
        library: &mut SchemaLibrary,
    ) -> Result<Vec<Version>, VersionsError> {
        let mut fingerprints = FingerprintTable::read(folder)?;
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let versions = Self::build(folder, &name, Self::read(folder, library)?)?;
        let versions = Self { name, versions };

        versions.validate(folder, &fingerprints, false)?;

        let new_versions: Vec<Version> = versions
            .versions
            .iter()
            .filter(|version| fingerprints.get(version.version).is_none())
            .map(|version| version.version)
            .collect();

        if !new_versions.is_empty() {
            for version in &versions.versions {
                fingerprints.insert(
                    version.version,
                    ReleaseFingerprint {
                        layout: version.fingerprint,
                        names: version.name_fingerprint,
                    },
                );
            }

            fingerprints.write(folder)?;
        }

        Ok(new_versions)
    }

    /// Builds version history from memory without fingerprint I/O.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid source or a minor that changes an existing layout.
    pub fn of_sources(name: &str, sources: &[(Version, &str)]) -> Result<Self, VersionsError> {
        Self::of_sources_in(name, sources, &mut SchemaLibrary::default())
    }

    pub(crate) fn of_sources_in(
        name: &str,
        sources: &[(Version, &str)],
        library: &mut SchemaLibrary,
    ) -> Result<Self, VersionsError> {
        let folder = Path::new(name);
        let mut versions = Vec::new();

        for (version, source) in sources {
            let file = Self::resolve_file(folder, *version);
            let definition =
                D::parse(source, library).map_err(|error| VersionsError::File { file, error })?;

            versions.push((*version, definition));
        }

        versions.sort_by_key(|(version, _)| *version);

        Ok(Self {
            name: name.to_owned(),
            versions: Self::build(folder, name, versions)?,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn all(&self) -> &[DefinitionVersion<D>] {
        &self.versions
    }

    #[must_use]
    pub fn latest(&self) -> Option<&DefinitionVersion<D>> {
        self.versions.last()
    }

    #[must_use]
    pub fn find_major(&self, major: u16) -> Option<MinorVersionTable<'_, D>> {
        let start = self
            .versions
            .iter()
            .position(|version| version.version.major == major)?;
        let end = self.versions[start..]
            .iter()
            .position(|version| version.version.major != major)
            .map_or(self.versions.len(), |end| start + end);

        Some(MinorVersionTable {
            versions: &self.versions[start..end],
        })
    }

    fn read(
        folder: &Path,
        library: &mut SchemaLibrary,
    ) -> Result<Vec<(Version, D)>, VersionsError> {
        let folder_error = |failure| VersionsError::Folder {
            folder: folder.to_owned(),
            failure,
        };
        let entries = std::fs::read_dir(folder)
            .map_err(|source| folder_error(FolderFailure::Read(source)))?;
        let mut versions = Vec::new();

        for entry in entries {
            let path = entry
                .map_err(|source| folder_error(FolderFailure::Read(source)))?
                .path();

            if path
                .extension()
                .is_none_or(|extension| extension != D::EXTENSION)
            {
                continue;
            }

            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let version: Version = stem.parse().map_err(|()| {
                folder_error(FolderFailure::VersionName {
                    stem: stem.clone(),
                    extension: D::EXTENSION,
                })
            })?;
            let source = std::fs::read_to_string(&path)
                .map_err(|source| folder_error(FolderFailure::ReadVersion { stem, source }))?;
            let definition = D::parse(&source, library)
                .map_err(|error| VersionsError::File { file: path, error })?;

            versions.push((version, definition));
        }

        versions.sort_by_key(|(version, _)| *version);

        Ok(versions)
    }

    fn build(
        folder: &Path,
        name: &str,
        versions: Vec<(Version, D)>,
    ) -> Result<Vec<DefinitionVersion<D>>, VersionsError> {
        if versions.is_empty() {
            return Err(VersionsError::Folder {
                folder: folder.to_owned(),
                failure: FolderFailure::NoVersions {
                    name: name.to_owned(),
                    extension: D::EXTENSION,
                },
            });
        }

        let mut ordered_versions: Vec<DefinitionVersion<D>> = Vec::with_capacity(versions.len());

        for (version, definition) in versions {
            let previous = ordered_versions.last().map(|previous| previous.version);
            let expected_version = match previous {
                Some(previous) if previous.major == version.major => {
                    Version::new(version.major, previous.minor + 1)
                }
                _ => Version::new(version.major, 0),
            };

            if version != expected_version {
                return Err(VersionsError::Folder {
                    folder: folder.to_owned(),
                    failure: FolderFailure::VersionOrder {
                        version,
                        next: expected_version,
                    },
                });
            }

            let additions = match ordered_versions
                .last()
                .filter(|previous| previous.version.major == version.major)
            {
                None => D::AdditionTable::default(),
                Some(previous) => D::compare(
                    &previous.definition,
                    &previous.additions,
                    &definition,
                    version.minor,
                )
                .map_err(|error| VersionsError::File {
                    file: Self::resolve_file(folder, version),
                    error: DefinitionError::new(
                        error.span,
                        format!(
                            "{}; only a new major version ({}.0) may do that",
                            error.message,
                            version.major + 1
                        ),
                    ),
                })?,
            };
            let fingerprint = definition.compute_fingerprint(&additions);
            let name_fingerprint = definition.name_fingerprint();

            ordered_versions.push(DefinitionVersion {
                version,
                definition,
                additions,
                fingerprint,
                name_fingerprint,
            });
        }

        Ok(ordered_versions)
    }

    fn validate(
        &self,
        folder: &Path,
        fingerprints: &FingerprintTable,
        released: bool,
    ) -> Result<(), VersionsError> {
        let folder_error = |failure| VersionsError::Folder {
            folder: folder.to_owned(),
            failure,
        };

        for (index, version) in self.versions.iter().enumerate() {
            match fingerprints.get(version.version) {
                Some(release) if release.layout != version.fingerprint => {
                    return Err(folder_error(FolderFailure::LayoutChange {
                        version: version.version,
                    }));
                }
                Some(release) if release.names != version.name_fingerprint => {
                    return Err(folder_error(FolderFailure::NameChange {
                        version: version.version,
                    }));
                }
                None if released && index + 1 < self.versions.len() => {
                    return Err(folder_error(FolderFailure::ReleaseMissing {
                        version: version.version,
                    }));
                }
                _ => {}
            }
        }

        if let Some(stray) = fingerprints.versions().find(|version| {
            !self
                .versions
                .iter()
                .any(|candidate| candidate.version == *version)
        }) {
            return Err(folder_error(FolderFailure::UnknownFile {
                version: stray,
                extension: D::EXTENSION,
            }));
        }

        Ok(())
    }

    fn resolve_file(folder: &Path, version: Version) -> PathBuf {
        folder.join(format!("{version}.{}", D::EXTENSION))
    }
}

impl<'v, D: VersionedDefinition> MinorVersionTable<'v, D> {
    #[must_use]
    pub fn major(&self) -> u16 {
        self.latest().version.major
    }

    #[must_use]
    pub fn latest(&self) -> &'v DefinitionVersion<D> {
        &self.versions[self.versions.len() - 1]
    }

    #[must_use]
    pub fn all(&self) -> &'v [DefinitionVersion<D>] {
        self.versions
    }

    #[must_use]
    pub fn get(&self, minor: u16) -> Option<&'v DefinitionVersion<D>> {
        self.versions.get(usize::from(minor))
    }
}

impl VersionedDefinition for crate::model::Schema {
    type AdditionTable = AdditionTable;

    const EXTENSION: &'static str = "schema";

    fn parse(source: &str, library: &mut SchemaLibrary) -> Result<Self, DefinitionError> {
        Self::parse_in(source, library)
    }

    fn compare(
        older: &Self,
        old_additions: &AdditionTable,
        newer: &Self,
        minor: u16,
    ) -> Result<AdditionTable, DefinitionError> {
        let mut comparison = TypeComparison::new(older, old_additions, newer, minor);

        comparison.compare_imports()?;
        comparison.compare_by_name(true)?;

        Ok(comparison.into_additions())
    }

    fn compute_fingerprint(&self, additions: &AdditionTable) -> u32 {
        TypeFingerprint::of_schema(self, additions)
    }

    fn name_fingerprint(&self) -> u32 {
        NameFingerprint::of_schema(self)
    }
}
