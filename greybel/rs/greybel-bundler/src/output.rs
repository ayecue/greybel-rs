use greybel_documents::Uri;
use greybel_source_map::SourceMap;

use crate::destination::Destination;
use crate::options::AutoCompile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    pub source: Uri,
    pub path: String,
    pub code: String,
    /// The source file and line of each line of `code`; empty for a file imported unchanged.
    pub source_map: SourceMap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOutput {
    pub root: Uri,
    pub files: Vec<OutputFile>,
    pub entries: Vec<String>,
    pub destination: Destination,
    pub auto_compile: Option<AutoCompile>,
}

impl BuildOutput {
    /// Characters Grey Hack saves per file (`OS.MAX_CHARS_FILE`), counted in UTF-16 units like its C# strings.
    pub const GAME_FILE_LIMIT: usize = 160_000;

    #[must_use]
    pub fn file(&self, path: &str) -> Option<&OutputFile> {
        self.files.iter().find(|file| file.path == path)
    }

    /// The in-game folder the files are written to: the resources folder of an auto-compiled build.
    #[must_use]
    pub fn upload_directory(&self) -> &str {
        if self.auto_compile.is_some() {
            &self.destination.resources
        } else {
            &self.destination.directory
        }
    }

    pub(crate) fn ingame_path(&self, file: &OutputFile) -> String {
        format!("{}/{}", self.upload_directory(), file.path)
    }
}
