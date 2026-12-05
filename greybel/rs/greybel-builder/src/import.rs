use greybel_bundler::{BuildOutput, Destination, OutputFile};
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_source_map::SourceMap;

use crate::deploy::GameDeployment;
use crate::protocol::{BuildFailure, Import};
use crate::{DeployObserver, SourceMapIndex};

pub struct ImportRun<'a> {
    message: &'a Import<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> ImportRun<'a> {
    pub const fn new(message: &'a Import<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    pub async fn run<P: AsyncResourceProvider>(
        &self,
        files: impl FnOnce(PathResolution) -> P,
    ) -> Result<u32, BuildFailure> {
        let message = self.message;
        let root = message.root_uri()?;
        let title = Some(root.basename().to_owned()).filter(|title| !title.is_empty());
        let provider = files(PathResolution::new(Vec::<String>::new()));
        let mut files = Vec::new();
        let sources = message.file_uris()?;

        for source in &sources {
            let code = provider.read(source).await.ok().flatten().ok_or_else(|| {
                BuildFailure::create_invalid(format!("{} can't be read", source.label()))
            })?;
            let path = PathResolution::strip_folder(&root, source)
                .filter(|path| !path.is_empty())
                .ok_or_else(|| {
                    BuildFailure::create_invalid(format!(
                        "{} isn't in {}",
                        source.label(),
                        root.label()
                    ))
                })?
                .to_owned();

            files.push(OutputFile {
                source: source.clone(),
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
            destination: Destination::new(
                &message.ingame_directory,
                &mut fastrand::Rng::new(),
                &sources,
            ),
            auto_compile: None,
            split_parts: 0,
        };

        GameDeployment {
            port: message.port,
            title,
            observer: self.observer,
        }
        .deploy(&output, None)
        .await?;

        Ok(count)
    }
}

impl Import<'_> {
    pub(crate) fn root_uri(&self) -> Result<Uri, BuildFailure> {
        Uri::parse(&self.root).map_err(BuildFailure::from_uri_error)
    }

    pub(crate) fn file_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.files
            .iter()
            .filter(|file| !SourceMapIndex::is_index_file(file))
            .map(|file| Uri::parse(file).map_err(BuildFailure::from_uri_error))
            .collect()
    }
}
