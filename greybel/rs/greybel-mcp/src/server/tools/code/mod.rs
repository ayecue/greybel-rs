//! Code navigation tools backed by the type analyzer: document symbols, symbol search, references, descriptions,
//! the call hierarchy and rename.

mod edit;
mod fix_list;
mod index;
mod project;
mod target;
mod text;
mod tools;

use project::CodeProject;
use schemars::JsonSchema;
use serde::Deserialize;
use target::SymbolTarget;

use crate::server::request::{RequestError, into_tool_contents};

#[derive(Debug, thiserror::Error)]
pub enum CodeError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("Provide either symbol, or path with line and column.")]
    Target,
    #[error("There is no symbol named \"{0}\".")]
    UnknownSymbol(String),
    #[error("\"{name}\" matches several symbols; use the full name or a position:\n{candidates}")]
    AmbiguousSymbol { name: String, candidates: String },
    #[error("{0} is not a GreyScript file of the project.")]
    UnknownFile(String),
    #[error("\"{0}\" is not a valid name.")]
    InvalidName(String),
    #[error("There is no fix {0}; quick_fixes lists them.")]
    UnknownFix(u32),
    #[error("Nothing at that position can be renamed.")]
    NotRenamable,
    #[error("{path} can't be written: {error}")]
    Write { path: String, error: std::io::Error },
}

into_tool_contents!(CodeError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DocumentSymbolsRequest {
    /// GreyScript file.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindSymbolRequest {
    /// Part of a symbol's name, ignoring case: `form` finds `App.utils.format`. With a dot it matches the name path: `utils.form`.
    pub query: String,
    /// File to search in, or a folder of the project to search; the current folder when absent.
    pub path: Option<String>,
    /// Include each symbol's source code.
    pub include_code: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CallDirection {
    /// Functions that call the function.
    Callers,
    /// Functions the function calls.
    Callees,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CallHierarchyRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    pub direction: CallDirection,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenameRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    /// The new name.
    pub new_name: String,
    /// List the edits without writing the files.
    pub dry_run: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct QuickFixListRequest {
    /// GreyScript file.
    pub path: String,
    /// One-based line; without it, the fixes of the entire file.
    pub line: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplyFixRequest {
    /// GreyScript file.
    pub path: String,
    /// The line given to quick_fixes, if any.
    pub line: Option<u32>,
    /// The fix's number in the quick_fixes list.
    pub fix: u32,
    /// List the edits without writing the files.
    pub dry_run: Option<bool>,
}
