pub mod dotnet;
pub mod duplex;
pub mod rust;
pub mod typescript;

mod files;
mod package;
mod registry;

use std::path::{Path, PathBuf};

use anyhow::Result;
pub use files::FileTree;
pub use package::{
    Dependency, LockChange, Package, Reference, RegistryPackage, Scope, Target, VersionChange,
};
pub use registry::LanguageRegistry;

use crate::edits::EditTable;

pub const FIRST_VERSION: &str = "0.1.0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionSource {
    Manifest,
    History,
}

pub trait Language: Sync {
    fn name(&self) -> &'static str;

    fn prefix(&self) -> &'static str;

    fn version_source(&self) -> VersionSource {
        VersionSource::Manifest
    }

    fn build_folders(&self) -> &'static [&'static str] {
        &[]
    }

    fn find_workspaces(&self, root: &Path, files: &[PathBuf]) -> Vec<PathBuf>;

    fn packages(&self, root: &Path, workspace: &Path) -> Result<Vec<Package>>;

    fn write_version(&self, change: &VersionChange<'_>, edits: &mut EditTable) -> Result<()>;

    /// Whether the package's newest version can still change, so that a release must lock it.
    fn has_open_version(&self, _root: &Path, _package: &Package) -> Result<bool> {
        Ok(false)
    }

    /// The names of the packages whose definitions the package's definition imports.
    fn read_imports(&self, _root: &Path, _package: &Package) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn lock_files(&self, _workspace: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn lock_changes(&self, _lock: &Path, _before: &str, _after: &str) -> Result<Vec<LockChange>> {
        Ok(Vec::new())
    }

    fn parse_registry_packages(&self, _text: &str) -> Result<Vec<RegistryPackage>> {
        Ok(Vec::new())
    }

    fn update_command(
        &self,
        _lock: &str,
        _packages: &[(&str, String)],
        _depth: usize,
    ) -> Result<Option<Vec<String>>> {
        Ok(None)
    }

    fn version_file(&self, _root: &Path, _package: &Package) -> Option<(PathBuf, String)> {
        None
    }
}
