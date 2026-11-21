//! Imports editor files into the game unchanged.

use greybel_bundler::{BuildOutput, Destination, OutputFile};
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_source_map::SourceMap;

use crate::deploy::GameDeployment;
use crate::protocol::{BuildFailure, Import};
use crate::{DeployObserver, SourceMapIndex};

/// An import of `message`'s editor files into the game; the deployment reports its progress and a message hook of
/// another version to `observer`.
pub struct ImportRun<'a> {
    message: &'a Import<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> ImportRun<'a> {
    pub const fn new(message: &'a Import<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    /// Reads the files from the provider returned by `files`, deploys them unchanged, and returns their count.
    pub async fn run<P: AsyncResourceProvider>(
        &self,
        files: impl FnOnce(PathResolution) -> P,
    ) -> Result<u32, BuildFailure> {
        let message = self.message;
        let root = message.root_uri()?;
        let provider = files(PathResolution::new(Vec::<String>::new()));
        let mut files = Vec::new();

        for source in message.file_uris()? {
            let code = provider.read(&source).await.ok().flatten().ok_or_else(|| {
                BuildFailure::invalid(format!("{} can't be read", source.label()))
            })?;
            let path = PathResolution::path_in(&root, &source)
                .filter(|path| !path.is_empty())
                .ok_or_else(|| {
                    BuildFailure::invalid(format!("{} isn't in {}", source.label(), root.label()))
                })?
                .to_owned();

            files.push(OutputFile {
                source,
                path,
                code,
                source_map: SourceMap::default(),
            });
        }

        let count = u32::try_from(files.len()).unwrap_or(u32::MAX);
        let output = BuildOutput {
            root,
            files,
            entries: Vec::new(),
            destination: Destination::new(&message.ingame_directory, &mut fastrand::Rng::new()),
            auto_compile: None,
        };

        GameDeployment {
            port: message.port,
            observer: self.observer,
        }
        .deploy(&output)
        .await?;

        Ok(count)
    }
}

impl Import<'_> {
    /// The document URI of the folder the files are imported from.
    pub(crate) fn root_uri(&self) -> Result<Uri, BuildFailure> {
        Uri::parse(&self.root).map_err(BuildFailure::invalid_uri)
    }

    /// The files' document URIs, without the build's source map index.
    pub(crate) fn file_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.files
            .iter()
            .filter(|file| !SourceMapIndex::is_index_file(file))
            .map(|file| Uri::parse(file).map_err(BuildFailure::invalid_uri))
            .collect()
    }
}
