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
use greyhack_terminal_video::FrameFeed;
use scheduler::{Clock, TokioScheduler};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::screen::RichTextScreen;
use crate::report::{self, HookVersionWarning};

pub struct TerminalRuntime {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
    pub memory: Arc<BTreeMap<Uri, String>>,
    pub root: Uri,
    pub split_rule: LineSplitRule,
    pub capture: Option<Rc<RefCell<TextScreen>>>,
    pub feed: Option<FrameFeed>,
}

impl TerminalRuntime {
    pub async fn start(
        self,
        environment: &Environment,
    ) -> Result<(RuntimeClient, UnboundedReceiver<StopNotice>), LaunchError> {
        let (stops, receiver) = mpsc::unbounded_channel();
        let clock: Rc<dyn Clock> = Rc::new(TokioScheduler::new());
        let stdout: Rc<dyn Stdout> = Rc::new(BufferedStdout::new(
            RichTextScreen::new(self.split_rule, self.capture).with_feed(self.feed),
            clock,
        ));
        let stdin = Rc::new(TerminalStdin::new(Rc::clone(&stdout)));
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([self.root]))
                .with_memory(self.memory);
        let seed = match environment {
            Environment::Mock { seed, .. } => Some(seed.as_ref()),
            Environment::Game { .. } => None,
        };
        let runtime = RuntimeClient::start(
            &self.launcher,
            &self.world,
            seed,
            Io { stdout, stdin },
            documents,
            Rc::new(TerminalReport { stops }),
        )
        .await?;

        Ok((runtime, receiver))
    }
}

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

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        HookVersionWarning {
            version: &notice.version,
            target_version: &notice.target_version,
        }
        .report();
    }
}
