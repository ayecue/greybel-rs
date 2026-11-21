//! Project build and standalone source-transformation operations.

use greybel_bundler::{BuildError, BuildOptions, Installer};
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_transpiler::{TranspileError, TranspileOptions};

use crate::deploy::{GameDeployment, GameFileLimit};
use crate::protocol::{Build, BuildFailure, BuildResult, BuiltFile, SourceLocation, Transform};
use crate::{DeployObserver, SourceMapIndex};

/// A build of `message`'s entries; a deployment reports its progress and a message hook of another version to
/// `observer`.
pub struct BuildRun<'a> {
    message: &'a Build<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> BuildRun<'a> {
    pub const fn new(message: &'a Build<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    /// Builds the entries with files from the provider `files` returns.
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
        };
        let resolution = PathResolution::new(message.extensions.iter().map(ToString::to_string));
        let provider = files(match entries.first() {
            Some(entry) => resolution.with_base_folder(root, entry),
            None => resolution.with_folders(root),
        });
        let output = match greybel_bundler::Build::new(options, &mut fastrand::Rng::new())
            .run_async(&entries, &provider)
            .await
        {
            Ok(output) => output,
            Err(error) => {
                let location = match &error {
                    BuildError::Transpile(TranspileError::Load(error)) => {
                        SourceLocation::of_syntax_error(error, &provider).await
                    }
                    _ => None,
                };

                return Err(BuildFailure::Invalid {
                    message: error.to_string(),
                    location,
                });
            }
        };
        let installer = match message.installer_length {
            Some(max_chars) => Installer::new(&output, max_chars as usize)
                .scripts()
                .map_err(|error| BuildFailure::invalid(error.to_string()))?
                .into_iter()
                .map(|script| BuiltFile {
                    path: script.name,
                    code: script.code,
                })
                .collect(),
            None => Vec::new(),
        };

        if let Some(port) = message.deploy_port {
            GameDeployment {
                port,
                observer: self.observer,
            }
            .deploy(&output)
            .await?;
        }

        let source_map_index = SourceMapIndex::of(&output).output_file();
        let oversized_files = output
            .files
            .iter()
            .filter_map(|file| GameFileLimit::violation(&file.path, &file.code))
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
            oversized_files: Some(oversized_files),
        })
    }
}

impl Build<'_> {
    /// The entries' document URIs.
    pub(crate) fn entry_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.entries
            .iter()
            .map(|entry| Uri::parse(entry).map_err(BuildFailure::invalid_uri))
            .collect()
    }

    /// The document URI of the project's root folder, when the request names one.
    pub(crate) fn root_uri(&self) -> Result<Option<Uri>, BuildFailure> {
        self.root
            .as_deref()
            .map(|root| Uri::parse(root).map_err(BuildFailure::invalid_uri))
            .transpose()
    }
}

impl Transform<'_> {
    /// Transforms the code alone, without a project.
    pub fn run(&self) -> Result<String, BuildFailure> {
        greybel_bundler::transform(&self.code, &TranspileOptions::from(&self.transpile))
            .map_err(|error| BuildFailure::invalid(error.to_string()))
    }
}
