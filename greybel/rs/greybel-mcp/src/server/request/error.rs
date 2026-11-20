use std::path::PathBuf;

use greybel_documents::DocumentError;
use greybel_project::ProjectError;

/// Failure to read a request's source, its project or its documents.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RequestError {
    #[error("Provide exactly one of code or path.")]
    SourceSelection,
    #[error("There is no file at {}.", path.display())]
    MissingFile { path: PathBuf },
    #[error("{0}")]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Document(#[from] DocumentError),
    #[error("Unknown key name \"{0}\"; see the description of `keys`.")]
    UnknownKey(String),
}

/// Converts a tool error to rmcp text content.
macro_rules! into_tool_contents {
    ($error:ty) => {
        impl rmcp::model::IntoContents for $error {
            fn into_contents(self) -> Vec<rmcp::model::ContentBlock> {
                rmcp::model::IntoContents::into_contents(self.to_string())
            }
        }
    };
}

pub(crate) use into_tool_contents;
