use greybel_bundler::{AssetBundle, AssetFile, PackBundle, PackEntry, PackError, PackSelection};
use greybel_documents::AsyncResourceProvider;

use crate::project::Project;

impl Project {
    /// The `build.pack` entries, each at DEFLATE `level` when given.
    #[must_use]
    pub fn pack_selection(&self, level: Option<u8>) -> PackSelection {
        PackSelection {
            entries: self
                .manifest
                .build
                .pack
                .iter()
                .map(|entry| PackEntry {
                    files: entry.files.clone(),
                    palette: entry.palette.clone(),
                    output: entry.output.clone(),
                    module: entry.module.clone(),
                    first_image: entry.first_image,
                    light_tables: entry.light_tables.clone(),
                    first_light_table: entry.first_light_table,
                    level: level.unwrap_or(entry.level),
                })
                .collect(),
        }
    }

    /// Packs the `build.pack` entries as a build does, without writing anything.
    pub async fn pack(
        &self,
        provider: &impl AsyncResourceProvider,
        level: Option<u8>,
    ) -> Result<PackBundle, PackError> {
        self.pack_selection(level)
            .collect(&self.folder, provider, &[])
            .await
    }

    /// The path of an upload file in the build's output folder, where a build writes it with the assets.
    #[must_use]
    pub fn pack_output_path(&self, part: &AssetFile) -> Option<String> {
        let bundle = AssetBundle {
            ingame_folder: self.asset_ingame_folder()?,
            files: Vec::new(),
        };

        Some(bundle.output_path(part, &self.manifest.build.ingame_directory))
    }
}
