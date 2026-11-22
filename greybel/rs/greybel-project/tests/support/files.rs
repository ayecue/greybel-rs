//! Files by path, read as a project's file system.

use std::collections::BTreeMap;

use greybel_documents::Uri;
use greybel_project::{OpenOptions, Project, ProjectError};

/// Texts by file path.
pub struct FileTable<'a>(pub &'a BTreeMap<&'static str, &'static str>);

impl FileTable<'_> {
    /// Reads a file of the table; none for a file it doesn't have.
    pub fn reader(&self) -> impl FnMut(&Uri) -> Option<String> + '_ {
        |uri| {
            self.0
                .get(uri.fs_path().as_str())
                .map(|text| (*text).to_owned())
        }
    }

    /// The project of `document`, opened in its folder without a profile.
    pub fn open(&self, document: &str) -> Result<Project, ProjectError> {
        let document = Uri::file(document);
        let folder = document.dirname().expect("a folder");

        Project::open(
            &document,
            OpenOptions {
                folder: &folder,
                profile: None,
                read: self.reader(),
            },
        )
    }
}
