use greybel_bundler::{AssetBundle, AssetSelection};
use greybel_documents::{AsyncResourceProvider, Uri};

use crate::protocol::{Launch, LaunchFailure};
use crate::uri::EditorUri as _;

impl Launch<'_> {
    /// The launch's assets, read through `provider` within its root folder; `None` when it has none.
    pub(crate) async fn collect_assets(
        &self,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Option<AssetBundle>, LaunchFailure> {
        let Some(settings) = &self.assets else {
            return Ok(None);
        };
        let root = match &self.root {
            Some(root) => Uri::parse(&root.to_canonical()),
            None => Uri::parse(&self.entry.to_canonical()).and_then(|entry| entry.dirname()),
        }
        .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let selection = AssetSelection {
            files: settings.files.clone(),
            exclude: settings.exclude.clone(),
            ingame_folder: settings.ingame_folder.clone(),
        };

        selection
            .collect(&root, provider)
            .await
            .map(Some)
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))
    }
}
