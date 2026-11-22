use std::path::{Path, PathBuf};

use typedef_schema::{Schema, VersionedDefinition};

/// The folders of versioned schemas below `typedef/fixtures/`.
pub const FIXTURE_FOLDERS: [&str; 1] = ["migration"];

/// The folders below `folder` that contain `.schema` files.
pub fn find_schema_folders(folder: &Path, folders: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut has_schemas = false;

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            find_schema_folders(&path, folders);
        } else if path
            .extension()
            .is_some_and(|extension| extension == Schema::EXTENSION)
        {
            has_schemas = true;
        }
    }

    if has_schemas {
        folders.push(folder.to_owned());
    }
}
