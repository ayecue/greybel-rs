use std::path::PathBuf;

use typedef_schema::SchemaLibrary;

pub const SETTINGS_1_0: &str = "enum Level { Warning, Error }\nstruct Settings { name: string, level?: Level }\nstruct Unused {}";
pub const SETTINGS_1_1: &str = "enum Level { Warning, Error, Fatal }\nstruct Settings { name: string, level?: Level, limit: u32 = 10 }\nstruct Unused {}\nstruct Extra {}";

pub const LEVEL: (&str, &str, &str) = (
    "level",
    "1.0",
    "enum Level { Warning, Error }\nconst MAX: u32 = 5;\nstruct Limit { level: Level = Warning }",
);

/// The text of `result`'s error, or an empty text when it succeeds.
pub fn describe_error<T>(result: Result<T, impl ToString>) -> String {
    result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

/// A folder of `.schema` versions under the target folder, removed when dropped.
pub struct SchemaFolder {
    pub path: PathBuf,
}

impl SchemaFolder {
    pub fn new(name: &str, versions: &[(&str, &str)]) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);

        let _ = std::fs::remove_dir_all(&path);

        std::fs::create_dir_all(&path).expect("the schema folder to be created");
        for (version, source) in versions {
            std::fs::write(path.join(format!("{version}.schema")), source)
                .expect("the schema version to be written");
        }

        Self { path }
    }

    pub fn write(&self, version: &str, source: &str) {
        std::fs::write(self.path.join(format!("{version}.schema")), source)
            .expect("the schema version to be written");
    }
}

impl Drop for SchemaFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A folder of schema folders under the target folder, removed when dropped: `<root>/<name>/<version>.schema`.
pub struct SchemaRoot {
    pub path: PathBuf,
}

impl SchemaRoot {
    pub fn new(name: &str, schemas: &[(&str, &str, &str)]) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);

        let _ = std::fs::remove_dir_all(&path);

        for (schema, version, source) in schemas {
            let folder = path.join(schema);

            std::fs::create_dir_all(&folder).expect("the schema folder to be created");
            std::fs::write(folder.join(format!("{version}.schema")), source)
                .expect("the schema version to be written");
        }

        Self { path }
    }

    pub fn library(&self) -> SchemaLibrary {
        SchemaLibrary::new([self.path.clone()])
    }
}

impl Drop for SchemaRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
