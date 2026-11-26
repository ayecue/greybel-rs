use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::request::ToolchainSelection;

const PACKAGE_MANIFEST: &str = "apps/ts/package.json";
const CARGO_LOCK: &str = "greybel/rs/Cargo.lock";

impl ToolchainSelection {
    pub fn read(root: &Path) -> Result<Self> {
        let manifest = Self::read_file(root, PACKAGE_MANIFEST)?;
        let lock = Self::read_file(root, CARGO_LOCK)?;

        Ok(Self {
            pnpm: Self::parse_package_manager(&manifest)
                .with_context(|| format!("{PACKAGE_MANIFEST} names no pnpm version"))?,
            wasm_bindgen: Self::parse_locked_version(&lock, "wasm-bindgen")
                .with_context(|| format!("{CARGO_LOCK} has no wasm-bindgen"))?,
        })
    }

    /// The version of `"packageManager": "pnpm@<version>"`.
    pub fn parse_package_manager(manifest: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(manifest).ok()?;

        value
            .get("packageManager")?
            .as_str()?
            .strip_prefix("pnpm@")
            .map(str::to_owned)
    }

    pub fn parse_locked_version(lock: &str, package: &str) -> Option<String> {
        let value: toml::Table = toml::from_str(lock).ok()?;

        value.get("package")?.as_array()?.iter().find_map(|entry| {
            let entry = entry.as_table()?;

            (entry.get("name")?.as_str()? == package)
                .then(|| entry.get("version")?.as_str().map(str::to_owned))?
        })
    }

    fn read_file(root: &Path, path: &str) -> Result<String> {
        fs::read_to_string(root.join(path)).with_context(|| format!("can't read {path}"))
    }
}
