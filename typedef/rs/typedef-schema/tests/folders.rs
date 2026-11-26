//! Validates the versions of the schema folders below `schemas/` and of typedef's versioned fixtures and their recorded
//! fingerprints, resolving imports among the folders next to each. Set `RELEASE_VERSIONS=1` to record unreleased
//! versions.

use std::path::Path;

use typedef_schema::{Schema, SchemaLibrary};

use crate::support::folders::{FIXTURE_FOLDERS, find_schema_folders};

#[test]
fn should_load_every_folder_of_schema_versions() {
    let mut folders = Vec::new();

    find_schema_folders(Path::new(env!("SCHEMAS")), &mut folders);
    folders.extend(
        FIXTURE_FOLDERS.map(|folder| Path::new(env!("TYPEDEF")).join("fixtures").join(folder)),
    );
    folders.sort();

    let failures: Vec<String> = folders
        .iter()
        .filter_map(|folder| {
            let parent = folder.parent().expect("a folder below a root").to_owned();
            let mut library = SchemaLibrary::new([parent]);

            if std::env::var_os("RELEASE_VERSIONS").is_some()
                && let Err(error) = library.release::<Schema>(folder)
            {
                return Some(error.to_string());
            }

            library
                .load::<Schema>(folder)
                .err()
                .map(|error| error.to_string())
        })
        .collect();

    assert!(
        folders.iter().any(|folder| folder.ends_with("greybel")),
        "no folder schemas/greybel"
    );
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
