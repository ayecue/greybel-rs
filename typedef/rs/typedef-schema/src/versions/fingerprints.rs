use std::collections::BTreeMap;
use std::path::Path;

use super::{FolderFailure, Version, VersionsError};

const FILE: &str = "fingerprints.json";
const LAYOUT: &str = "layout";
const NAMES: &str = "names";

/// The layout and names fingerprints recorded for a released version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseFingerprint {
    pub layout: u32,
    pub names: u32,
}

/// Released versions mapped to their fingerprints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintTable(BTreeMap<Version, ReleaseFingerprint>);

impl FingerprintTable {
    /// Loads recorded fingerprints from a definition folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the fingerprint file cannot be read or parsed.
    pub fn read(folder: &Path) -> Result<Self, VersionsError> {
        let path = folder.join(FILE);
        let error = |failure| VersionsError::Folder {
            folder: folder.to_owned(),
            failure,
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(source) => return Err(error(FolderFailure::FingerprintRead(source))),
        };
        let entries: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text)
            .map_err(|source| error(FolderFailure::FingerprintMap(source.to_string())))?;

        entries
            .into_iter()
            .map(|(version, value)| {
                let parsed_version = version.parse().map_err(|()| {
                    error(FolderFailure::FingerprintVersion {
                        version: version.clone(),
                    })
                })?;
                let fingerprints = Self::parse_fingerprints(&value).ok_or_else(|| {
                    error(FolderFailure::FingerprintMap(format!(
                        "`{version}` isn't `{{ \"layout\": N, \"names\": N }}`"
                    )))
                })?;

                Ok((parsed_version, fingerprints))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    #[must_use]
    pub fn get(&self, version: Version) -> Option<ReleaseFingerprint> {
        self.0.get(&version).copied()
    }

    pub fn versions(&self) -> impl Iterator<Item = Version> + '_ {
        self.0.keys().copied()
    }

    pub(crate) fn insert(&mut self, version: Version, fingerprints: ReleaseFingerprint) {
        self.0.entry(version).or_insert(fingerprints);
    }

    fn parse_fingerprints(value: &serde_json::Value) -> Option<ReleaseFingerprint> {
        let number = |key: &str| {
            value
                .get(key)?
                .as_u64()
                .and_then(|number| u32::try_from(number).ok())
        };

        Some(ReleaseFingerprint {
            layout: number(LAYOUT)?,
            names: number(NAMES)?,
        })
    }

    pub(crate) fn write(&self, folder: &Path) -> Result<(), VersionsError> {
        let entries: Vec<String> = self
            .0
            .iter()
            .map(|(version, fingerprints)| {
                format!(
                    "  \"{version}\": {{ \"{LAYOUT}\": {}, \"{NAMES}\": {} }}",
                    fingerprints.layout, fingerprints.names
                )
            })
            .collect();
        let text = if entries.is_empty() {
            "{}\n".to_owned()
        } else {
            format!("{{\n{}\n}}\n", entries.join(",\n"))
        };

        std::fs::write(folder.join(FILE), text).map_err(|source| VersionsError::Folder {
            folder: folder.to_owned(),
            failure: FolderFailure::FingerprintWrite(source),
        })
    }
}
