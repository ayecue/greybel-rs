use std::path::PathBuf;

use super::Version;
use crate::error::DefinitionError;

/// Version folder load, validation, or release error.
#[derive(Debug, thiserror::Error)]
pub enum FolderFailure {
    #[error("can't be read: {0}")]
    Read(#[source] std::io::Error),
    #[error("can't read {stem}: {source}")]
    ReadVersion {
        stem: String,
        #[source]
        source: std::io::Error,
    },
    #[error("`{stem}.{extension}` must be named after its version, such as `1.0.{extension}`")]
    VersionName {
        stem: String,
        extension: &'static str,
    },
    #[error("has no versions of `{name}`; add a file such as `1.0.{extension}`")]
    NoVersions {
        name: String,
        extension: &'static str,
    },
    #[error("has version {version} where {next} is expected next")]
    VersionOrder { version: Version, next: Version },
    #[error("{version} changed its layout after it was released; give the change a new version")]
    LayoutChange { version: Version },
    #[error("{version} changed its names after it was released; give the change a new version")]
    NameChange { version: Version },
    #[error("{version} isn't released: release it with `RELEASE_VERSIONS=1 cargo test`")]
    ReleaseMissing { version: Version },
    #[error("fingerprints.json records {version}, but there is no {version}.{extension}")]
    UnknownFile {
        version: Version,
        extension: &'static str,
    },
    #[error("can't read fingerprints.json: {0}")]
    FingerprintRead(#[source] std::io::Error),
    #[error(
        "fingerprints.json isn't a map of versions to their layout and names fingerprints: {0}"
    )]
    FingerprintMap(String),
    #[error("fingerprints.json records `{version}`, which isn't a version")]
    FingerprintVersion { version: String },
    #[error("can't write fingerprints.json: {0}")]
    FingerprintWrite(#[source] std::io::Error),
}

/// Version folder or version file error.
#[derive(Debug, thiserror::Error)]
pub enum VersionsError {
    #[error("{}: {failure}", folder.display())]
    Folder {
        folder: PathBuf,
        #[source]
        failure: FolderFailure,
    },
    #[error("{}:{error}", file.display())]
    File {
        file: PathBuf,
        error: DefinitionError,
    },
}
