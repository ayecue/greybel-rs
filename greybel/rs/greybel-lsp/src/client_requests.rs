use gen_lsp_types::{LspRequestMethod, MessageDirection, Request};
use serde::{Deserialize, Serialize};

/// Server request for a URI's file contents.
pub enum ReadFile {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadFileRequest {
    pub uri: String,
}

impl Request for ReadFile {
    type Params = ReadFileRequest;
    type Result = Option<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ServerToClient;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/read-file");
}

/// Server request for file URIs matching include and exclude globs.
pub enum FileSearch {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindFilesRequest {
    pub include: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<String>,
}

impl Request for FileSearch {
    type Params = FindFilesRequest;
    type Result = Vec<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ServerToClient;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/find-files");
}

/// Client request for the files a document imports through `#include`, `#include type`, `#import` and `import_code`,
/// directly or through other imported files, in the order they are imported. The document is not listed; missing
/// files are skipped.
pub enum ImportSearch {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSearchRequest {
    pub uri: String,
}

impl Request for ImportSearch {
    type Params = ImportSearchRequest;
    type Result = Vec<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ClientToServer;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/imported-files");
}
