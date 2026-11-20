//! Implements `import_into_game` for unchanged files in Grey Hack single-player when game access is enabled.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};

use greybel_builder::DeployObserver;
use greybel_builder::protocol::{BuildFailure, DeployProgress, HookVersionNotice, Import};
use greybel_documents_fs_provider::FsProvider;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ProgressNotificationParam, ProgressToken};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, HookVersionWarning, RequestError, RequestProject, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum ImportError {
    #[error("{source}")]
    AbsolutePath {
        _path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("There are no files at {path}.")]
    NoFile { path: String },
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", BuildFailureText(failure))]
    Import { failure: BuildFailure },
}

into_tool_contents!(ImportError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ImportRequest {
    /// File or folder path whose contents are imported unchanged.
    pub path: String,
    /// Destination folder in-game; defaults to the project setting, `/root/`.
    pub ingame_directory: Option<String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    pub profile: Option<String>,
}

#[tool_router(router = import_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Imports a file or folder unchanged into Grey Hack's single-player game through the message hook."
    )]
    async fn import_into_game(
        &self,
        Parameters(params): Parameters<ImportRequest>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, ImportError> {
        let target = std::path::absolute(Path::new(&params.path)).map_err(|source| {
            ImportError::AbsolutePath {
                _path: PathBuf::from(&params.path),
                source,
            }
        })?;
        let files = FsProvider::files(&target);

        if files.is_empty() {
            return Err(ImportError::NoFile { path: params.path });
        }

        let ingame_directory = match params.ingame_directory {
            Some(directory) => directory,
            None => RequestProject::open(&files[0], params.profile.as_deref())?
                .manifest
                .build
                .ingame_directory
                .clone(),
        };
        let message = Import {
            root: FsProvider::uri(target.parent().unwrap_or(&target))
                .to_string()
                .into(),
            files: files
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .into(),
            ingame_directory: ingame_directory.as_str().into(),
            port: self.options.port,
        };
        let (notifications, mut queue) = unbounded_channel();
        let observer = ImportObserver {
            warning: RefCell::new(None),
            progress: context
                .meta
                .get_progress_token()
                .map(|token| (token, notifications)),
            step: Cell::new(0),
        };
        let import = async move {
            let count = greybel_builder::import(&message, FsProvider::new, &observer).await;

            (count, observer.warning.into_inner())
        };
        let forward = async {
            while let Some(notification) = queue.recv().await {
                let _ = context.peer.notify_progress(notification).await;
            }
        };
        let ((count, warning), ()) = tokio::join!(import, forward);
        let count = count.map_err(|failure| ImportError::Import { failure })?;

        let noun = if count == 1 { "file" } else { "files" };
        let warning = warning
            .map(|warning| format!("\n{warning}"))
            .unwrap_or_default();

        Ok(format!(
            "Imported {count} {noun} into {ingame_directory}.{warning}"
        ))
    }
}

/// Records a message hook of another version and sends each progress report as an MCP progress notification when
/// the request has a progress token.
struct ImportObserver {
    warning: RefCell<Option<HookVersionWarning>>,
    progress: Option<(ProgressToken, UnboundedSender<ProgressNotificationParam>)>,
    step: Cell<u32>,
}

impl DeployObserver for ImportObserver {
    fn on_hook_version(&self, notice: &HookVersionNotice<'_>) {
        *self.warning.borrow_mut() = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }

    fn on_progress(&self, progress: &DeployProgress<'_>) {
        let Some((token, notifications)) = &self.progress else {
            return;
        };
        let step = self.step.get() + 1;

        self.step.set(step);

        let _ = notifications.send(
            ProgressNotificationParam::new(token.clone(), f64::from(step))
                .with_message(progress.to_string()),
        );
    }
}
