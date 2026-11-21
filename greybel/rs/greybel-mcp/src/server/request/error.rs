use std::path::PathBuf;

use greybel_documents::DocumentError;
use greybel_project::ProjectError;

/// Failure to read a request's source, its project or its documents.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RequestError {
    #[error(
        "Provide exactly one of `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); \
         {names} were given."
    )]
    SeveralSources { names: String },
    #[error(
        "Provide exactly one of `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); \
         none was given."
    )]
    NoSource,
    #[error("`entry` selects an entry of a `project`; give `project` too or use `path`.")]
    EntryWithoutProject,
    #[error("There is no greybel.json at {}.", path.display())]
    MissingManifest { path: PathBuf },
    #[error("{location} lists no `entries`; give the program with `path`.")]
    NoEntries { location: String },
    #[error("{location} has several `entries`; choose one with `entry`: {}.", entries.join(", "))]
    EntryChoice {
        location: String,
        entries: Vec<String>,
    },
    #[error("{location} has no entry `{entry}`; its `entries` are {}.", entries.join(", "))]
    UnknownEntry {
        location: String,
        entry: String,
        entries: Vec<String>,
    },
    #[error("This tool takes a file: give `path` or `project` instead of `code`.")]
    FileRequirement,
    #[error("There is no file at {}.", path.display())]
    MissingFile { path: PathBuf },
    #[error("There is no file at `{start}`. Source code goes in `code`; `path` names a file.")]
    MissingSourceFile {
        /// The path's first line, shortened to `SourceDocument::PREVIEW_LENGTH` characters.
        start: String,
    },
    #[error("{0}")]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Document(#[from] DocumentError),
    #[error(
        "This server doesn't run programs in the game; that needs a server started with `greybel mcp --allow-game`."
    )]
    GameAccess,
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
