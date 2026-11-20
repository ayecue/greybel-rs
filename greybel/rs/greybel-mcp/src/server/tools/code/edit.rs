use greybel_core::{ColumnSettings, LineIndex};
use greybel_documents_fs_provider::FsProvider;
use greybel_type_analyzer::WorkspaceEdit;

use super::{CodeError, CodeProject};

/// Applies a rename's edits to the files on disk.
pub struct EditWriter<'p> {
    project: &'p CodeProject,
}

impl<'p> EditWriter<'p> {
    pub const fn new(project: &'p CodeProject) -> Self {
        Self { project }
    }

    pub fn write(&self, edit: &WorkspaceEdit) -> Result<(), CodeError> {
        for (uri, edits) in &edit.changes {
            let display = FsProvider::display_path(uri);
            let (Some(path), Some(mut text)) = (FsProvider::path(uri), self.project.text(uri))
            else {
                return Err(CodeError::UnknownFile(display));
            };
            let lines = LineIndex::new(&text);
            let mut ranges: Vec<(usize, usize, &str)> = edits
                .iter()
                .filter_map(|edit| {
                    let start = lines.offset(edit.range.start, ColumnSettings::default())? as usize;
                    let end = lines.offset(edit.range.end, ColumnSettings::default())? as usize;

                    Some((start, end, edit.new_text.as_str()))
                })
                .collect();

            ranges.sort_by_key(|&(start, _, _)| std::cmp::Reverse(start));

            for (start, end, new_text) in ranges {
                text.replace_range(start..end, new_text);
            }

            std::fs::write(&path, text).map_err(|error| CodeError::Write {
                path: display,
                error,
            })?;
        }

        Ok(())
    }
}
