use std::collections::BTreeMap;
use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;

use super::RequestError;

/// Request-supplied code or a file.
pub(crate) enum Source {
    Code(String),
    File(Uri),
}

impl Source {
    /// Virtual current-folder document of request-supplied code; its imports resolve from the current folder.
    const CODE_FILE: &str = "code.src";

    /// The source of exactly one of the request fields `code` and `path`.
    pub fn of(code: Option<String>, path: Option<String>) -> Result<Self, RequestError> {
        match (code, path) {
            (Some(code), None) => Ok(Self::Code(code)),
            (None, Some(path)) => Self::file_uri(&path).map(Self::File),
            _ => Err(RequestError::SourceSelection),
        }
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
