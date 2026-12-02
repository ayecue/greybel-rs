use std::path::{Path, PathBuf};

/// A temporary folder, removed when dropped.
pub struct PluginFolder {
    path: PathBuf,
}

impl PluginFolder {
    pub fn create(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "greyhack-browser-bridge-{name}-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&path);

        std::fs::create_dir_all(&path).expect("the folder is created");

        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, file: &str, contents: &str) {
        let path = self.path.join(file);

        std::fs::create_dir_all(path.parent().expect("the file has a folder"))
            .expect("the folder is created");
        std::fs::write(path, contents).expect("the file is written");
    }
}

impl Drop for PluginFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
