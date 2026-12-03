use std::future::{Future, pending};
use std::rc::Rc;

use greybel_documents::{AsyncResourceProvider, PathResolution};
use greybel_interpreter::Clock;
use greybel_io::Io;

use crate::protocol::{
    BreakpointReport, BreakpointResolution, GameFrame, GameLayout, HookVersionNotice,
    LaunchFailure, LogMessage, ProfileReport, StopNotice,
};
use crate::world::WorldFuture;

pub trait Host: 'static {
    type Provider: AsyncResourceProvider + 'static;

    fn provider(&self, resolution: PathResolution) -> Self::Provider;

    fn io(&self) -> Io;

    fn clock(&self) -> Rc<dyn Clock>;

    fn report_stop(&self, notice: &StopNotice);

    fn report_log(&self, message: &LogMessage<'_>);

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn report_profile(&self, _report: &ProfileReport<'_>) {}

    fn report_breakpoint_resolution(&self, _resolution: &BreakpointResolution<'_>) {}

    fn report_breakpoints(&self, _report: &BreakpointReport<'_>) {}

    fn report_game_frame(&self, _frame: &GameFrame) {}

    fn report_game_layout(&self, _layout: &GameLayout) {}

    /// Reports that the program starts, after the world and the assets are ready.
    fn report_program_start(&self) {}

    fn create_world(&self, _seed: &str) -> WorldFuture {
        Box::pin(async { Err(LaunchFailure::Unavailable) })
    }

    fn close_event(&self) -> impl Future<Output = ()> + 'static {
        pending()
    }
}
