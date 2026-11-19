use serde_json::json;

use super::{Manifest, RunSettings};

/// The `greybel.json` a new project starts with: its schema, its entry files and the simulated world's seed. Other
/// settings use their defaults, which the schema describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseManifest {
    entries: Vec<String>,
}

impl BaseManifest {
    pub const SCHEMA_URL: &str = "https://documentation.greyscript.org/greybel.schema.json";

    /// `entries` are build and run paths relative to the project folder.
    #[must_use]
    pub fn new(entries: Vec<String>) -> Self {
        Self { entries }
    }

    /// The entry of a project folder whose files are named `files`: `main` with an import extension, or else the only
    /// file with one. `None` when neither exists.
    #[must_use]
    pub fn detect_entry<'a>(files: impl IntoIterator<Item = &'a str>) -> Option<String> {
        let sources: Vec<&str> = files
            .into_iter()
            .filter(|file| {
                file.rsplit_once('.').is_some_and(|(stem, extension)| {
                    !stem.is_empty() && Manifest::DEFAULT_EXTENSIONS.contains(&extension)
                })
            })
            .collect();

        Manifest::DEFAULT_EXTENSIONS
            .iter()
            .map(|extension| format!("main.{extension}"))
            .find(|main| sources.contains(&main.as_str()))
            .or_else(|| match sources.as_slice() {
                [only] => Some((*only).to_owned()),
                _ => None,
            })
    }

    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    #[must_use]
    pub fn manifest(&self) -> Manifest {
        Manifest {
            schema: Some(Self::SCHEMA_URL.to_owned()),
            entries: self.entries.clone(),
            ..Manifest::default()
        }
    }

    /// The file's text: pretty-printed JSON ending with a line break.
    #[must_use]
    pub fn text(&self) -> String {
        let value = json!({
            "$schema": Self::SCHEMA_URL,
            "entries": self.entries,
            "run": { "seed": RunSettings::DEFAULT_SEED },
        });

        format!(
            "{}\n",
            serde_json::to_string_pretty(&value).expect("a JSON value serializes")
        )
    }
}
