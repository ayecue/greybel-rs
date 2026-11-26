use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "protocol";

pub const DUPLEX_DEFINITIONS: [&str; 1] = ["conformance"];

pub const EXTERNAL_FOLDERS: [&str; 2] = [
    "duplex-driver-worker/test/support/echo",
    "duplex-driver-worker/test/support/offered-echo",
];

pub fn collect_definition_folders(folder: &Path, definition_folders: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut has_definitions = false;

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_definition_folders(&path, definition_folders);
        } else if path
            .extension()
            .is_some_and(|extension| extension == EXTENSION)
        {
            has_definitions = true;
        }
    }

    if has_definitions {
        definition_folders.push(folder.to_owned());
    }
}
