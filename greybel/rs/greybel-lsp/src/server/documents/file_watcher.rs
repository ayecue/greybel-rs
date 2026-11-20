use gen_lsp_types as lsp;

use crate::server::Server;
use crate::server::state::Expectation;

/// The `workspace/didChangeWatchedFiles` registration: changes of files of the server's file pattern, and the
/// creation and deletion of every path. A glob can't select folders, and a client reports a folder moved into or out
/// of the workspace as the folder only, so creations and deletions of other files arrive too; each costs the server
/// a glob match and, for a path outside excluded folders, one attempt to list it as a folder.
#[derive(Debug, Default)]
pub(in crate::server) struct FileWatcher {
    /// The glob of the current registration.
    pattern: Option<String>,
}

impl FileWatcher {
    /// `WatchKind.Create | WatchKind.Delete`.
    const CREATE_AND_DELETE: lsp::WatchKind = lsp::WatchKind::Custom(1 | 4);
    const EVERY_PATH: &str = "**/*";
    const ID: &str = "greybel-file-watcher";
    const METHOD: &str = "workspace/didChangeWatchedFiles";
}

impl Server {
    /// Registers a watcher for the file pattern, replacing a registration of another pattern. Does nothing for a
    /// client without dynamic registration of watched files.
    pub(in crate::server) fn watch_files(&mut self) {
        if !self.client.watcher_registration {
            return;
        }

        let pattern = self.settings.file_pattern();

        if self.file_watcher.pattern.as_ref() == Some(&pattern) {
            return;
        }

        if self.file_watcher.pattern.is_some() {
            let unregistration = lsp::Unregistration {
                id: FileWatcher::ID.to_owned(),
                method: FileWatcher::METHOD.to_owned(),
            };

            self.outbound.request::<lsp::UnregistrationRequest>(
                lsp::UnregistrationParams::new(vec![unregistration]),
                Expectation::Registration,
            );
        }

        let options = lsp::DidChangeWatchedFilesRegistrationOptions::new(vec![
            lsp::FileSystemWatcher::new(
                lsp::GlobPattern::Pattern(pattern.clone()),
                Some(lsp::WatchKind::Change),
            ),
            lsp::FileSystemWatcher::new(
                lsp::GlobPattern::Pattern(FileWatcher::EVERY_PATH.to_owned()),
                Some(FileWatcher::CREATE_AND_DELETE),
            ),
        ]);
        let registration = lsp::Registration::new(
            FileWatcher::ID.to_owned(),
            FileWatcher::METHOD.to_owned(),
            serde_json::to_value(options).ok(),
        );

        self.outbound.request::<lsp::RegistrationRequest>(
            lsp::RegistrationParams::new(vec![registration]),
            Expectation::Registration,
        );
        self.file_watcher.pattern = Some(pattern);
    }
}
