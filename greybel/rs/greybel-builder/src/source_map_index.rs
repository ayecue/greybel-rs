//! The source maps of a build's files, stored in the output folder so that positions in built files, such as the
//! line of an error the game reports, translate back to the source.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

#[cfg(feature = "program")]
use greybel_bundler::BuildOutput;
use greybel_source_map::{Location, SourceMap};
use serde::{Deserialize, Serialize};

use crate::protocol::BuiltFile;

/// Each built file's source map, by its path in the output folder, and the in-game folder the files go to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceMapIndex {
    /// In-game folder the built files are written to: the build folder, or its resources folder for an
    /// auto-compiled build.
    pub ingame_directory: String,
    pub files: BTreeMap<String, SourceMap>,
}

impl SourceMapIndex {
    /// File name of the index in an output folder; imports into the game skip it.
    pub const FILE_NAME: &str = ".greybel-source-maps.json";

    /// The index of `output`'s files.
    #[cfg(feature = "program")]
    #[must_use]
    pub fn of(output: &BuildOutput) -> Self {
        Self {
            ingame_directory: output.upload_directory().trim_end_matches('/').to_owned(),
            files: output
                .files
                .iter()
                .map(|file| (file.path.clone(), file.source_map.clone()))
                .collect(),
        }
    }

    /// The index as the file [`Self::FILE_NAME`] of the output folder.
    #[must_use]
    pub fn output_file(&self) -> BuiltFile {
        BuiltFile {
            path: Self::FILE_NAME.to_owned(),
            code: serde_json::to_string(self).expect("a source map index serializes"),
        }
    }

    /// The index in `folder`, `None` when it has none.
    ///
    /// # Errors
    ///
    /// Returns the error of reading or parsing the file.
    pub fn read_from(folder: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(folder.join(Self::FILE_NAME)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };

        serde_json::from_str(&text)
            .map(Some)
            .map_err(io::Error::other)
    }

    /// Whether `path` names an index file, which imports skip.
    #[must_use]
    pub fn is_index_file(path: &str) -> bool {
        path.rsplit(['/', '\\']).next() == Some(Self::FILE_NAME)
    }

    /// The output-folder path of `file`: an output-folder path, an in-game path in [`Self::ingame_directory`], or
    /// another path that ends with the output-folder path of exactly one file, such as the build folder instead of
    /// the resources folder of an auto-compiled build.
    #[must_use]
    pub fn file_path(&self, file: &str) -> Option<&str> {
        if let Some((path, _)) = self.files.get_key_value(file) {
            return Some(path);
        }

        if let Some((path, _)) = file
            .strip_prefix(self.ingame_directory.as_str())
            .and_then(|path| path.strip_prefix('/'))
            .and_then(|path| self.files.get_key_value(path))
        {
            return Some(path);
        }

        let mut matches = self
            .files
            .keys()
            .filter(|path| file.ends_with(&format!("/{path}")));
        let path = matches.next()?;

        matches.next().is_none().then_some(path.as_str())
    }

    /// The source file and line of `line` of the built `file`, an output-folder or in-game path.
    #[must_use]
    pub fn locate(&self, file: &str, line: u32) -> Option<Location<'_>> {
        self.files.get(self.file_path(file)?)?.locate(line)
    }
}
