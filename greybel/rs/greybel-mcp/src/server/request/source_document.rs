use std::collections::BTreeMap;
use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;

use super::RequestError;

/// Request-supplied code or a file.
pub(crate) enum SourceDocument {
    Code(String),
    File(Uri),
}

impl SourceDocument {
    /// Virtual current-folder document of request-supplied code; its imports resolve from the current folder.
    const CODE_FILE: &str = "code.src";
    /// Maximum number of characters from a missing `path` shown in its error.
    pub const PREVIEW_LENGTH: usize = 40;

    /// The file at the request field `path`; a missing file's error shows the start of `path`, which may be code.
    pub fn of_path(path: &str) -> Result<Self, RequestError> {
        Self::file_uri(path)
            .map(Self::File)
            .map_err(|_| RequestError::MissingSourceFile {
                start: Self::preview(path),
            })
    }

    /// The URI of the file at `path`.
    pub fn file_uri(path: &str) -> Result<Uri, RequestError> {
        let path = Path::new(path);

        if path.is_file() {
            Ok(FsProvider::uri(path))
        } else {
            Err(RequestError::MissingFile {
                path: path.to_owned(),
            })
        }
    }

    /// The first line of `path`, shortened to [`Self::PREVIEW_LENGTH`] characters; a model may have put source code
    /// there.
    fn preview(path: &str) -> String {
        let first_line = path.lines().next().unwrap_or_default();
        let mut start: String = first_line.chars().take(Self::PREVIEW_LENGTH).collect();

        if start.len() < path.len() {
            start.push('…');
        }

        start
    }

    /// The entry document and the in-memory documents that replace files: `code.src` for supplied code.
    pub fn documents(self) -> (Uri, BTreeMap<Uri, String>) {
        match self {
            Self::Code(code) => {
                let entry = FsProvider::uri(Path::new(Self::CODE_FILE));

                (entry.clone(), BTreeMap::from([(entry, code)]))
            }
            Self::File(entry) => (entry, BTreeMap::new()),
        }
    }
}
