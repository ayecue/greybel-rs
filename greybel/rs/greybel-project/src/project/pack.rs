use greybel_bundler::{AssetBundle, AssetFile, PackBundle, PackEntry, PackError, PackSelection};
use greybel_documents::AsyncResourceProvider;

use crate::project::Project;

impl Project {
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
                    level: level.unwrap_or(entry.level),
                })
                .collect(),
        }
    }

    pub async fn pack(
        &self,
        provider: &impl AsyncResourceProvider,
        level: Option<u8>,
    ) -> Result<PackBundle, PackError> {
        self.pack_selection(level)
            .collect(&self.folder, provider, &[])
            .await
    }

    #[must_use]
    pub fn pack_output_path(&self, part: &AssetFile) -> Option<String> {
        let bundle = AssetBundle {
            ingame_folder: self.asset_ingame_folder()?,
            files: Vec::new(),
        };

        Some(bundle.output_path(part, &self.manifest.build.ingame_directory))
    }
}
