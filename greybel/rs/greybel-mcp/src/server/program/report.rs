use std::cell::RefCell;
use std::rc::Rc;

use greybel_runtime::protocol::{
    BreakpointResolution, GameFrame, HookVersionNotice, LogMessage, ProfileReport, StopNotice,
};
use greybel_runtime_client::RuntimeReport;
use tokio::sync::mpsc::UnboundedSender;

use super::FunctionProfileTable;
use super::input::ProgramInput;
use super::notices::NoticeContainer;
use super::screen::ScreenCapture;
use crate::server::request::HookVersionWarning;

pub struct ProgramReport {
    pub(super) input: Rc<ProgramInput>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) stops: UnboundedSender<StopNotice>,
    pub(super) notices: Rc<RefCell<NoticeContainer>>,
}

impl RuntimeReport for ProgramReport {
    fn stop(&self, notice: StopNotice) {
        let _ = self.stops.send(notice);
    }

    fn log(&self, _message: &LogMessage<'_>) {}

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        self.notices.borrow_mut().hook_version_warning = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }

    fn report_profile(&self, report: &ProfileReport<'_>) {
        self.notices.borrow_mut().function_profile = Some(FunctionProfileTable::new(report));
    }

    fn report_breakpoint_resolution(&self, resolution: BreakpointResolution<'static>) {
        self.notices
            .borrow_mut()
            .breakpoint_resolutions
            .push(resolution);
    }

    fn report_game_frame(&self, frame: &GameFrame) {
        self.screen.borrow_mut().record_game_frame(frame);
    }

    fn report_program_start(&self) {
        self.input.start_now();
        self.screen.borrow_mut().start_clock();
    }
}
