use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{HookVersionNotice, LaunchFailure, LogMessage, StopNotice};
use greybel_runtime::{Host, Io, LaunchWorld, WorldFuture};
use scheduler::{Clock, TokioScheduler};
use tokio::sync::mpsc::UnboundedSender;

use super::KeyPress;
use super::screen::{ScreenCapture, ScreenStdin, ScreenStdout};
use crate::server::request::HookVersionWarning;

/// Runtime host using a memory filesystem overlay, `TextScreen` output, and preloaded input lines and keys.
pub struct ProgramHost {
    pub(super) memory: Arc<BTreeMap<Uri, String>>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<RefCell<VecDeque<String>>>,
    pub(super) keys: Rc<RefCell<VecDeque<KeyPress>>>,
    /// World consumed when the launch starts.
    pub(super) world: RefCell<Option<LaunchWorld>>,
    pub(super) hook_version_warning: Rc<RefCell<Option<HookVersionWarning>>>,
    pub(super) stops: UnboundedSender<StopNotice>,
}

impl Host for ProgramHost {
    type Provider = FsProvider;

    fn provider(&self, resolution: PathResolution) -> FsProvider {
        FsProvider::new(resolution).with_memory(Arc::clone(&self.memory))
    }

    fn io(&self) -> Io {
        Io {
            stdout: Rc::new(ScreenStdout {
                screen: Rc::clone(&self.screen),
            }),
            stdin: Rc::new(ScreenStdin {
                screen: Rc::clone(&self.screen),
                lines: Rc::clone(&self.input),
                keys: Rc::clone(&self.keys),
                down_key: RefCell::new(None),
                start: tokio::time::Instant::now(),
            }),
        }
    }

    fn clock(&self) -> Rc<dyn Clock> {
        Rc::new(TokioScheduler::new())
    }

    fn world(&self, _seed: &str) -> WorldFuture {
        let world = self
            .world
            .borrow_mut()
            .take()
            .ok_or(LaunchFailure::Unavailable);

        Box::pin(async move { world })
    }

    fn report_stop(&self, notice: &StopNotice) {
        let _ = self.stops.send(notice.clone());
    }

    fn report_log(&self, _message: &LogMessage<'_>) {}

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        *self.hook_version_warning.borrow_mut() = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }
}
