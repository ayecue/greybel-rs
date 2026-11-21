use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use greybel_daemon_client::{LaunchError, ProgramLauncher};
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{BufferedStdout, Io, Stdout, TextScreen};
use greybel_io_terminal::TerminalStdin;
use greybel_runtime::protocol::{Environment, HookVersionNotice, LogMessage, StopNotice};
use greybel_runtime_client::{RuntimeClient, RuntimeReport, RuntimeWorld};
use greyhack_terminal_text::LineSplitRule;
use scheduler::{Clock, TokioScheduler};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::screen::RichTextScreen;
use crate::report::{self, HookVersionWarning};

/// The terminal of a runtime that the machine's daemon starts: the program's output goes to this process's terminal,
/// its input comes from the keyboard, and its files from disk, with `memory` read first.
pub struct TerminalRuntime;

/// Where a terminal runtime starts, which files it reads first, and how it shows output.
pub struct TerminalSetup {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
    pub memory: Arc<BTreeMap<Uri, String>>,
    /// Folder the runtime finds project files in.
    pub root: Uri,
    pub split_rule: LineSplitRule,
    /// Records the printed rich text.
    pub capture: Option<Rc<RefCell<TextScreen>>>,
}

impl TerminalRuntime {
    /// Starts the runtime of `setup` for launches in `environment`: the world of its seed for a simulated one, none for
    /// Grey Hack. Returns it with its debugger stop receiver.
    ///
    /// # Errors
    ///
    /// Returns why the runtime couldn't start.
    pub async fn start(
        setup: TerminalSetup,
        environment: &Environment,
    ) -> Result<(RuntimeClient, UnboundedReceiver<StopNotice>), LaunchError> {
        let (stops, receiver) = mpsc::unbounded_channel();
        let clock: Rc<dyn Clock> = Rc::new(TokioScheduler::new());
        let stdout: Rc<dyn Stdout> = Rc::new(BufferedStdout::new(
            RichTextScreen::new(setup.split_rule, setup.capture),
            clock,
        ));
        let stdin = Rc::new(TerminalStdin::new(Rc::clone(&stdout)));
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([setup.root]))
                .with_memory(setup.memory);
        let seed = match environment {
            Environment::Mock { seed, .. } => Some(seed.as_ref()),
            Environment::Game { .. } => None,
        };
        let runtime = RuntimeClient::start(
            &setup.launcher,
            &setup.world,
            seed,
            Io { stdout, stdin },
            documents,
            Rc::new(TerminalReport { stops }),
        )
        .await?;

        Ok((runtime, receiver))
    }
}

/// Prints logpoints and hook-version warnings and passes debugger stops on.
struct TerminalReport {
    stops: UnboundedSender<StopNotice>,
}

impl RuntimeReport for TerminalReport {
    fn stop(&self, notice: StopNotice) {
        let _ = self.stops.send(notice);
    }

    fn log(&self, message: &LogMessage<'_>) {
        match &message.location {
            Some(location) => eprintln!(
                "{}: {}",
                report::SourcePlace::new(&location.uri, location.line, location.character),
                message.text
            ),
            None => eprintln!("{}", message.text),
        }
    }

    fn hook_version(&self, notice: &HookVersionNotice<'_>) {
        HookVersionWarning {
            version: &notice.version,
            target_version: &notice.target_version,
        }
        .report();
    }
}
