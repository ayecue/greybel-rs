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

pub struct BuildOutput<'a> {
    pub files: Vec<&'a BuiltFile>,
    pub source_map_index: Option<&'a BuiltFile>,
    pub size_violations: &'a [String],
    pub ingame_directory: String,
    pub has_auto_compile: bool,
}

impl BuildOutput<'_> {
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

            let _ = writeln!(
                text,
                "Wrote {} ({} of 160,000 characters).",
                path.display(),
                file.code.encode_utf16().count()
            );
        }

        Ok(text)
    }

    pub fn destination_note(&self) -> String {
        if self.has_auto_compile {
            format!(
                "In-game folder: {} (a generated resource folder for auto-compile). `import_code` paths use it; local output files keep their relative paths.\n",
                self.ingame_directory
            )
        } else {
            format!(
                "In-game folder: {}. `import_code` paths use it.\n",
                self.ingame_directory
            )
        }
    }

    pub fn size_warnings(&self) -> String {
        let mut text = String::new();

        for violation in self.size_violations {
            let _ = writeln!(text, "Warning: {violation} Import or deploy fails for it.");
        }

        text
    }

    pub fn code(&self) -> String {
        let mut text = String::new();

        for file in &self.files {
            let _ = writeln!(
                text,
                "--- {} ({} of 160,000 characters)\n{}\n",
                file.path,
                file.code.encode_utf16().count(),
                file.code
            );
        }

        text
    }
}
