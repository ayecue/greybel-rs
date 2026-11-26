use std::future::{Future, pending};
use std::rc::Rc;

use greybel_documents::{AsyncResourceProvider, PathResolution};
use greybel_interpreter::Clock;
use greybel_io::Io;

use crate::protocol::{HookVersionNotice, LaunchFailure, LogMessage, StopNotice};
use crate::world::WorldFuture;

pub trait Host: 'static {
    type Provider: AsyncResourceProvider + 'static;

    fn provider(&self, resolution: PathResolution) -> Self::Provider;

    fn io(&self) -> Io;

    fn clock(&self) -> Rc<dyn Clock>;

    fn report_stop(&self, notice: &StopNotice);

    fn report_log(&self, message: &LogMessage<'_>);

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn create_world(&self, _seed: &str) -> WorldFuture {
        Box::pin(async { Err(LaunchFailure::Unavailable) })
    }

    fn close_event(&self) -> impl Future<Output = ()> + 'static {
        pending()
    }
}
