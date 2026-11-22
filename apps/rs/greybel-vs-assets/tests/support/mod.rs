//! Paths and package metadata used by the asset tests.

pub mod package_json;
pub mod settings;
pub mod vscode_settings;

use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn greybel_vs() -> PathBuf {
    Path::new(env!("APPS_TS")).join("greybel-vs")
}

pub fn package() -> Value {
    let path = greybel_vs().join("package.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));

    serde_json::from_str(&text).expect("package.json is JSON")
}

/// The settings `package.json` declares, as its groups of them have them.
pub fn declared_settings() -> Vec<(String, Value)> {
    package()["contributes"]["configuration"]
        .as_array()
        .expect("groups of settings")
        .iter()
        .flat_map(|group| {
            group["properties"]
                .as_object()
                .expect("a group's settings")
                .iter()
                .map(|(key, setting)| (key.clone(), setting.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Writes `text` to `path` with `UPDATE_TS=1`, then requires `path` to contain it.
pub fn assert_up_to_date(path: &Path, text: &str) {
    if std::env::var_os("UPDATE_TS").is_some() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
        std::fs::write(path, text).expect("the file is written");
    }

    let current = std::fs::read_to_string(path).unwrap_or_default();

    assert!(
        current == text,
        "{} is out of date; run `UPDATE_TS=1 cargo test -p greybel-vs-assets`",
        path.display()
    );
}
