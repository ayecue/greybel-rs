use std::path::PathBuf;

use typedef_schema::SchemaLibrary;

/// A schema folder `<schema>/<version>.schema` under the target folder, removed when dropped.
pub struct SchemaRoot {
    pub path: PathBuf,
}

impl SchemaRoot {
    pub fn new(name: &str, schema: &str, versions: &[(&str, &str)]) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let folder = path.join(schema);

        let _ = std::fs::remove_dir_all(&path);

        std::fs::create_dir_all(&folder).expect("the schema folder to be created");
        for (version, source) in versions {
            std::fs::write(folder.join(format!("{version}.schema")), source)
                .expect("the schema to be written");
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
