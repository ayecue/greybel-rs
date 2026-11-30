use greybel_bundler::{
    AssetBundle, AssetSelection, BuildError, BuildOptions, BuildOutput, Installer, OutputFile,
};
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_transpiler::{TranspileError, TranspileOptions};

use crate::deploy::GameDeployment;
use crate::protocol::{
    AssetSettings, Build, BuildFailure, BuildResult, BuiltFile, SourceLocation, Transform,
};
use crate::{DeployObserver, SourceMapIndex};

pub struct BuildRun<'a> {
    message: &'a Build<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> BuildRun<'a> {
    pub const fn new(message: &'a Build<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    pub async fn run<P: AsyncResourceProvider>(
        &self,
        files: impl FnOnce(PathResolution) -> P,
    ) -> Result<BuildResult, BuildFailure> {
        let message = self.message;
        let entries = message.entry_uris()?;
        let root = message.root_uri()?;
        let options = BuildOptions {
            transpile: TranspileOptions::from(&message.transpile),
            ingame_directory: message.ingame_directory.to_string(),
            output_name: message.output_name.as_ref().map(ToString::to_string),
            auto_compile: message.auto_compile.as_ref().map(|auto_compile| {
                greybel_bundler::AutoCompile {
                    allow_import: auto_compile.allow_import,
                }
            }),
            split: message
                .split
                .as_ref()
                .map(|split| greybel_bundler::SplitOptions {
                    max_chars: split.max_chars as usize,
                }),
        };
        let resolution = PathResolution::new(message.extensions.iter().map(ToString::to_string));
        let provider = files(match entries.first() {
            Some(entry) => resolution.with_base_folder(root, entry),
            None => resolution.with_folders(root),
        });
        let output = match greybel_bundler::Build::new(options, &mut fastrand::Rng::new(), &entries)
            .run_async(&entries, &provider)
            .await
        {
            Ok(output) => output,
            Err(error) => {
                let location = match &error {
                    BuildError::Transpile(TranspileError::Load(error)) => {
                        SourceLocation::from_syntax_error(error, &provider).await
                    }
                    _ => None,
                };

                return Err(BuildFailure::Invalid {
                    message: error.to_string(),
                    location,
                });
            }
        };
        let assets = Self::collect_assets(message, &output, &provider).await?;
        let installer = Self::create_installer(message, &output, assets.as_ref())?;

        if let Some(port) = message.deploy_port {
            let deployment = GameDeployment {
                port,
                observer: self.observer,
            };

            deployment.deploy(&output).await?;

            if let Some(assets) = assets.as_ref().filter(|assets| !assets.files.is_empty()) {
                deployment.deploy_assets(assets, &output.root).await?;
            }
        }

        let built_assets =
            assets.map(|assets| Self::list_assets(&assets, &message.ingame_directory));

        let source_map_index = SourceMapIndex::from_build_output(&output).output_file();
        let size_violations = output
            .files
            .iter()
            .filter_map(OutputFile::size_violation)
            .collect::<Vec<_>>();

        Ok(BuildResult {
            root: output.root.to_string(),
            files: output
                .files
                .into_iter()
                .map(|file| BuiltFile {
                    path: file.path,
                    code: file.code,
                })
                .collect(),
            installer,
            source_map_index: Some(source_map_index),
            oversized_files: Some(size_violations),
            split_parts: (output.split_parts > 0)
                .then_some(u32::try_from(output.split_parts).unwrap_or(u32::MAX)),
            assets: built_assets,
        })
    }
}

impl BuildRun<'_> {
    async fn collect_assets(
        message: &Build<'_>,
        output: &BuildOutput,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Option<AssetBundle>, BuildFailure> {
        let Some(settings) = &message.assets else {
            return Ok(None);
        };
        let project_folder = message.root_uri()?.unwrap_or_else(|| output.root.clone());

        AssetSelection::from(settings)
            .collect(&project_folder, provider)
            .await
            .and_then(|bundle| bundle.check_collisions(output).map(|()| Some(bundle)))
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))
    }

    fn create_installer(
        message: &Build<'_>,
        output: &BuildOutput,
        assets: Option<&AssetBundle>,
    ) -> Result<Vec<BuiltFile>, BuildFailure> {
        let Some(max_chars) = message.installer_length else {
            return Ok(Vec::new());
        };
        let installer = Installer::new(output, max_chars as usize);
        let installer = match assets {
            Some(assets) => installer.with_assets(assets),
            None => installer,
        };

        Ok(installer
            .scripts()
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))?
            .into_iter()
            .map(|script| BuiltFile {
                path: script.name,
                code: script.code,
            })
            .collect())
    }

    fn list_assets(assets: &AssetBundle, ingame_directory: &str) -> Vec<BuiltFile> {
        assets
            .files
            .iter()
            .map(|file| BuiltFile {
                path: assets.output_path(file, ingame_directory),
                code: file.content.clone(),
            })
            .collect()
    }
}

impl Build<'_> {
    pub(crate) fn entry_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.entries
            .iter()
            .map(|entry| Uri::parse(entry).map_err(BuildFailure::from_uri_error))
            .collect()
    }

    pub(crate) fn root_uri(&self) -> Result<Option<Uri>, BuildFailure> {
        self.root
            .as_deref()
            .map(|root| Uri::parse(root).map_err(BuildFailure::from_uri_error))
            .transpose()
    }
}

impl Transform<'_> {
    pub fn run(&self) -> Result<String, BuildFailure> {
        greybel_bundler::transform(&self.code, &TranspileOptions::from(&self.transpile))
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))
    }
}

impl From<&AssetSettings> for AssetSelection {
    fn from(settings: &AssetSettings) -> Self {
        Self {
            files: settings.files.clone(),
            exclude: settings.exclude.clone(),
            ingame_folder: settings.ingame_folder.clone(),
        }
    }
}
