use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use greybel_toolchain::ToolchainStore;

/// The `toolchains.json` of a store.
pub struct ToolchainIndexFile {
    path: PathBuf,
}

impl ToolchainIndexFile {
    pub fn of(store: &ToolchainStore) -> Self {
        Self {
            path: store.folder().join("toolchains.json"),
        }
    }

    /// Writes an index, in the format greybel-toolchain writes, whose `versions` were last used an hour ago.
    pub fn write_hour_old(&self, versions: &[&str]) {
        let hour_ago = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("after the epoch")
            .as_secs()
            - 3600;
        let records: Vec<String> = versions
            .iter()
            .map(|version| format!(r#""{version}":{{"lastUse":{hour_ago}}}"#))
            .collect();

        std::fs::write(
            &self.path,
            format!(r#"{{"toolchains":{{{}}}}}"#, records.join(",")),
        )
        .expect("writes toolchains.json");
    }
}
