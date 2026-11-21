use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use greybel_builder::protocol::BuiltFile;

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("Can't write {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// The files of a build and its installer scripts, and the built files' source map index.
pub struct BuildOutput<'a> {
    pub files: Vec<&'a BuiltFile>,
    pub source_map_index: Option<&'a BuiltFile>,
    /// Why Grey Hack can't save each of the files longer than its per-file limit, as the builder reports.
    pub size_violations: &'a [String],
}

impl BuildOutput<'_> {
    /// Writes the files and the source map index into `folder`, creating folders, and lists the files' paths.
    pub fn write_to(&self, folder: &Path) -> Result<String, WriteError> {
        let mut text = String::new();

        if let Some(file) = self.source_map_index {
            let path = folder.join(&file.path);

            std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(&path, &file.code))
                .map_err(|source| WriteError::Io { path, source })?;
        }

        for file in &self.files {
            let path = folder.join(&file.path);

            path.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, &file.code))
                .map_err(|source| WriteError::Io {
                    path: path.clone(),
                    source,
                })?;

            let _ = writeln!(text, "Wrote {}.", path.display());
        }

        Ok(text)
    }

    /// Warnings for files exceeding Grey Hack's per-file character limit, one per line.
    pub fn size_warnings(&self) -> String {
        let mut text = String::new();

        for violation in self.size_violations {
            let _ = writeln!(text, "Warning: {violation} Import or deploy fails for it.");
        }

        text
    }

    /// The path and code of each file.
    pub fn code(&self) -> String {
        let mut text = String::new();

        for file in &self.files {
            let _ = writeln!(text, "--- {}\n{}\n", file.path, file.code);
        }

        text
    }
}
