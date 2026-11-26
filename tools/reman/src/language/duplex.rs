use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use super::{Language, Package, VersionChange, VersionSource};
use crate::edits::EditTable;

const EXTENSION: &str = "protocol";
const HISTORY_FOLDER: &str = ".history";
const NOTES_EXTENSION: &str = "notes";

pub struct Duplex;

impl Language for Duplex {
    fn name(&self) -> &'static str {
        "duplex"
    }

    fn prefix(&self) -> &'static str {
        "duplex"
    }

    fn version_source(&self) -> VersionSource {
        VersionSource::History
    }

    fn find_workspaces(&self, _root: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
        let parent = |path: &Path| path.parent().map(Path::to_path_buf).unwrap_or_default();
        let folders = files
            .iter()
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == EXTENSION)
            })
            .map(|file| parent(file))
            .collect::<BTreeSet<_>>();
        let mut workspaces = BTreeSet::new();

        for folder in &folders {
            let above = parent(folder);
            let siblings = folders
                .iter()
                .filter(|other| parent(other) == above)
                .count();

            workspaces.insert(if siblings > 1 { above } else { folder.clone() });
        }

        workspaces.into_iter().collect()
    }

    fn packages(&self, root: &Path, workspace: &Path) -> Result<Vec<Package>> {
        let folders = if Self::read_version(root, workspace)?.is_some() {
            vec![workspace.to_owned()]
        } else {
            let mut folders = Vec::new();

            for entry in std::fs::read_dir(root.join(workspace))? {
                let entry = entry?;

                if entry.file_type()?.is_dir() {
                    folders.push(workspace.join(entry.file_name()));
                }
            }

            folders.sort();

            folders
        };
        let mut packages = Vec::new();

        for folder in folders {
            let Some(version) = Self::read_version(root, &folder)? else {
                continue;
            };

            packages.push(Package {
                name: folder
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path: folder,
                version: Some(version),
                dependencies: Vec::new(),
                references: Vec::new(),
                is_unpublished: false,
                binary: false,
                library: true,
            });
        }

        Ok(packages)
    }

    fn write_version(&self, change: &VersionChange<'_>, _edits: &mut EditTable) -> Result<()> {
        bail!(
            "{}: a definition's version comes from its history; record {} with `duplex commit` instead",
            change.package.path.display(),
            change.version
        )
    }
}

impl Duplex {
    fn read_version(root: &Path, folder: &Path) -> Result<Option<String>> {
        let history = root.join(folder).join(HISTORY_FOLDER);
        let mut newest_major: Option<u64> = None;

        if !history.is_dir() {
            return Ok(None);
        }

        for entry in std::fs::read_dir(&history)? {
            let name = PathBuf::from(entry?.file_name());

            if name
                .extension()
                .is_none_or(|extension| extension != NOTES_EXTENSION)
            {
                continue;
            }

            if let Some(major) = name
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.parse().ok())
            {
                newest_major = newest_major.max(Some(major));
            }
        }

        let Some(major) = newest_major else {
            return Ok(None);
        };
        let notes = std::fs::read_to_string(history.join(format!("{major}.{NOTES_EXTENSION}")))?;

        Ok(notes
            .lines()
            .rev()
            .filter_map(|line| line.strip_prefix("# "))
            .find_map(|heading| heading.split_whitespace().next())
            .map(str::to_owned))
    }
}
