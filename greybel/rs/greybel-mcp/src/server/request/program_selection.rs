use std::path::{Path, PathBuf};

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{OpenOptions, Project};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{OptionalText, RequestError, SourceDocument};

/// The program of a request: GreyScript `code`, a file at `path`, or an entry of a `project`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct ProgramSelection {
    /// GreyScript source, with imports resolved from the current folder. Its file is `code.src`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub code: Option<String>,
    /// Path of a GreyScript file; the `greybel.json` in its folder or above applies.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// A project: the folder of its `greybel.json`, or that file. The program is one of its `entries`, chosen with
    /// `entry`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub project: Option<String>,
    /// With `project`, which of its `entries` to use: the entry as `greybel.json` lists it, such as `src/main.src`, or
    /// its file name; optional when the project has one entry.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub entry: Option<String>,
}

/// A project's `entries`, as `greybel.json` lists them and as files.
struct EntryTable {
    /// The `greybel.json` file, for messages.
    location: String,
    entries: Vec<(String, Uri)>,
}

impl ProgramSelection {
    /// Whether no program was given.
    pub const fn is_empty(&self) -> bool {
        self.code.is_none() && self.path.is_none() && self.project.is_none() && self.entry.is_none()
    }

    /// The source of exactly one of `code`, `path` and `project`; a project's entry is chosen with `entry`.
    pub fn source(self) -> Result<SourceDocument, RequestError> {
        let names: Vec<&str> = [
            ("`code`", self.code.is_some()),
            ("`path`", self.path.is_some()),
            ("`project`", self.project.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, is_present)| is_present.then_some(name))
        .collect();

        if names.len() > 1 {
            return Err(RequestError::SeveralSources {
                names: names.join(" and "),
            });
        }

        if self.entry.is_some() && self.project.is_none() {
            return Err(RequestError::EntryWithoutProject);
        }

        match (self.code, self.path, self.project) {
            (Some(code), None, None) => Ok(SourceDocument::Code(code)),
            (None, Some(path), None) => SourceDocument::of_path(&path),
            (None, None, Some(project)) => EntryTable::read(&project)?
                .select(self.entry.as_deref())
                .map(SourceDocument::File),
            _ => Err(RequestError::NoSource),
        }
    }

    /// The files of `path`, or the chosen entry of `project`, or with no `entry` every one of its entries; `code`
    /// is refused.
    pub fn files(self) -> Result<Vec<Uri>, RequestError> {
        if self.code.is_some() {
            return Err(RequestError::FileRequirement);
        }

        match (&self.project, &self.entry) {
            (Some(project), None) if self.path.is_none() => EntryTable::read(project)?.into_files(),
            _ => match self.source()? {
                SourceDocument::File(uri) => Ok(vec![uri]),
                SourceDocument::Code(_) => Err(RequestError::FileRequirement),
            },
        }
    }
}

impl EntryTable {
    /// The entries of the project at `project`: a folder with `greybel.json`, or that file.
    pub fn read(project: &str) -> Result<Self, RequestError> {
        let path = Path::new(project);
        let manifest: PathBuf = if path.is_dir() {
            path.join(Project::FILE_NAME)
        } else {
            path.to_owned()
        };
        if !manifest.is_file() {
            return Err(RequestError::MissingManifest { path: manifest });
        }

        let uri = FsProvider::uri(&manifest);
        let folder = uri.dirname().unwrap_or_else(|_| uri.clone());
        let options = OpenOptions {
            folder: &folder,
            profile: None,
            read: FsProvider::text,
        };
        let project = Project::open(&uri, options)?;
        let entries = project
            .manifest
            .entries
            .iter()
            .filter_map(|entry| Some((entry.clone(), project.resolve(entry)?)))
            .collect();

        Ok(Self {
            location: manifest.display().to_string(),
            entries,
        })
    }

    /// The entry named `entry` (as listed, or its file name), or the only one.
    pub fn select(self, entry: Option<&str>) -> Result<Uri, RequestError> {
        let names: Vec<String> = self.entries.iter().map(|(name, _)| name.clone()).collect();

        match entry {
            None => match self.entries.as_slice() {
                [] => Err(RequestError::NoEntries {
                    location: self.location,
                }),
                [(_, uri)] => Ok(uri.clone()),
                _ => Err(RequestError::EntryChoice {
                    location: self.location,
                    entries: names,
                }),
            },
            Some(entry) => {
                let name = entry.trim_start_matches("./");

                self.entries
                    .into_iter()
                    .find(|(entry_name, uri)| {
                        entry_name.trim_start_matches("./") == name
                            || Path::new(&uri.fs_path()).ends_with(name)
                    })
                    .map(|(_, uri)| uri)
                    .ok_or_else(|| RequestError::UnknownEntry {
                        location: self.location,
                        entry: entry.to_owned(),
                        entries: names,
                    })
            }
        }
    }

    /// Every entry's file; an error when there are none.
    pub fn into_files(self) -> Result<Vec<Uri>, RequestError> {
        if self.entries.is_empty() {
            return Err(RequestError::NoEntries {
                location: self.location,
            });
        }

        Ok(self.entries.into_iter().map(|(_, uri)| uri).collect())
    }
}
