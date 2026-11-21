use std::cell::RefCell;
use std::rc::Rc;

use greybel_runtime::protocol::{HookVersionNotice, LogMessage, StopNotice};
use greybel_runtime_client::RuntimeReport;
use tokio::sync::mpsc::UnboundedSender;

use super::input::ProgramInput;
use crate::server::request::HookVersionWarning;

/// Passes a program's debugger stops on, records the hook-version warning and starts the key clock; logpoints are
/// ignored.
pub struct ProgramReport {
    pub(super) input: Rc<ProgramInput>,
    pub(super) stops: UnboundedSender<StopNotice>,
    pub(super) hook_version_warning: Rc<RefCell<Option<HookVersionWarning>>>,
}

impl RuntimeReport for ProgramReport {
    fn stop(&self, notice: StopNotice) {
        let _ = self.stops.send(notice);
    }

    fn log(&self, _message: &LogMessage<'_>) {}

    fn hook_version(&self, notice: &HookVersionNotice<'_>) {
        *self.hook_version_warning.borrow_mut() = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }

    fn program_start(&self) {
        self.input.start_now();
    }
}
