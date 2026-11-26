mod types;

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::{
    CodeRequest, CodeResponse, ErrorResponse, ProjectDocument, SavedWorkspace, Workspace,
};

/// Why a workspace is rejected, beyond what `schemas/editor-service` declares.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    #[error(
        "The files have more than {} characters together.",
        Workspace::MAX_CHARACTERS
    )]
    TooLarge,
    #[error("The entry \"{0}\" is not one of the files.")]
    MissingEntry(String),
}

impl Workspace {
    /// The file of a project saved as plain code.
    pub const DEFAULT_ENTRY: &str = "main.src";
    pub const MAX_CHARACTERS: usize = 1_200_000;

    /// Checks the rules the schema doesn't declare: the entry is one of the files, and they have at most
    /// [`Self::MAX_CHARACTERS`] together. A workspace decoded with validation meets the schema's requirements.
    pub fn verify_files(&self) -> Result<(), WorkspaceError> {
        if !self.files.contains_key(&self.entry) {
            return Err(WorkspaceError::MissingEntry(self.entry.clone()));
        }

        if self.count_characters() > Self::MAX_CHARACTERS {
            return Err(WorkspaceError::TooLarge);
        }

        Ok(())
    }

    /// The characters of all files.
    pub fn count_characters(&self) -> usize {
        self.files
            .values()
            .map(|content| content.chars().count())
            .sum()
    }

    /// SHA-256 of the entry and the files in path order, each length-prefixed.
    pub fn content_hash(&self) -> Vec<u8> {
        let mut hasher = Sha256::new();

        Self::hash_field(&mut hasher, &self.entry);

        for (path, content) in &self.files {
            Self::hash_field(&mut hasher, path);
            Self::hash_field(&mut hasher, content);
        }

        hasher.finalize().to_vec()
    }

    fn hash_field(hasher: &mut Sha256, text: &str) {
        hasher.update((text.len() as u64).to_le_bytes());
        hasher.update(text.as_bytes());
    }
}

/// The `content` text of the legacy `/code` API: plain code for a single `main.src`, otherwise the web editor's
/// project document `{"greybel": "project", "version": 1, "entry", "files"}`.
pub struct LegacyContent;

impl LegacyContent {
    const MARKER: &str = "project";
    const VERSION: u32 = 1;

    /// The workspace of the `content` a client sends: a project document's, checked against the schema's
    /// requirements, else a single `main.src` with the text.
    ///
    /// # Errors
    ///
    /// Returns the path, line and column of the first value of a project document that violates a requirement.
    pub fn decode(text: &str) -> Result<Workspace, typecast_json::Error> {
        if Self::is_document(text) {
            return Self::read_document(text, true).map(Self::to_workspace);
        }

        Ok(Self::to_single_file(text))
    }

    /// The workspace of the `content` of a row of greybel-editor-be, which didn't check its project documents.
    pub fn read_legacy(text: &str) -> Workspace {
        match Self::read_document(text, false) {
            Ok(document) if Self::is_marked(&document) => Self::to_workspace(document),
            _ => Self::to_single_file(text),
        }
    }

    pub fn encode(workspace: &Workspace) -> String {
        if workspace.entry == Workspace::DEFAULT_ENTRY
            && workspace.files.len() == 1
            && let Some(code) = workspace.files.get(Workspace::DEFAULT_ENTRY)
        {
            return code.clone();
        }

        let document = ProjectDocument {
            entry: workspace.entry.clone(),
            files: workspace.files.clone(),
            greybel: Self::MARKER.to_owned(),
            version: Self::VERSION,
        };

        String::from_utf8(Json::to_bytes(&document).unwrap_or_default()).unwrap_or_default()
    }

    /// Whether `text` is a project document, valid or not.
    fn is_document(text: &str) -> bool {
        Self::read_document(text, false).is_ok_and(|document| Self::is_marked(&document))
    }

    fn is_marked(document: &ProjectDocument) -> bool {
        document.greybel == Self::MARKER && document.version == Self::VERSION
    }

    fn read_document(text: &str, validates: bool) -> Result<ProjectDocument, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(validates);
        let document = ProjectDocument::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(document)
    }

    fn to_workspace(document: ProjectDocument) -> Workspace {
        Workspace {
            entry: document.entry,
            files: document.files,
        }
    }

    fn to_single_file(text: &str) -> Workspace {
        Workspace {
            entry: Workspace::DEFAULT_ENTRY.to_owned(),
            files: BTreeMap::from([(Workspace::DEFAULT_ENTRY.to_owned(), text.to_owned())]),
        }
    }
}
