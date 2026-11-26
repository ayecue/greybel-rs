//! The source maps of a build's files, stored in the output folder so that positions in built files, such as the
//! line of an error the game reports, translate back to the source.

mod types;

use std::io;
use std::path::Path;

#[cfg(feature = "program")]
use greybel_bundler::BuildOutput;
use greybel_source_map::{LineMap, SourceMap};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::SourceMapIndex;

use crate::protocol::BuiltFile;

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
                .map(|file| (file.path.clone(), LineMap::of(&file.source_map)))
                .collect(),
        }
    }

    /// The index as the file [`Self::FILE_NAME`] of the output folder.
    #[must_use]
    pub fn output_file(&self) -> BuiltFile {
        BuiltFile {
            path: Self::FILE_NAME.to_owned(),
            code: String::from_utf8(Json::to_bytes(self).expect("a source map index encodes"))
                .expect("JSON is UTF-8"),
        }
    }

    /// The index in `folder`, `None` when it has none.
    ///
    /// # Errors
    ///
    /// Returns the error of reading the file or of a file that isn't an index.
    pub fn read_from(folder: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(folder.join(Self::FILE_NAME)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let index = Self::decode_with_validation(&mut reader, &Validation::Any)
            .map_err(io::Error::other)?;

        reader.verify_end().map_err(io::Error::other)?;

        Ok(Some(index))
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

    /// The source map of the built `file`, an output-folder or in-game path.
    #[must_use]
    pub fn find_source_map(&self, file: &str) -> Option<SourceMap> {
        self.files
            .get(self.file_path(file)?)
            .map(LineMap::to_source_map)
    }
}
