use std::future::{Future, pending};
use std::rc::Rc;

use greybel_documents::{AsyncResourceProvider, PathResolution};
use greybel_interpreter::{Clock, Stdin, Stdout};

use crate::protocol::{HookVersionNotice, LaunchFailure, LogMessage, StopNotice};
use crate::world::WorldFuture;

/// Runtime resources and events: documents, standard I/O, clock, stop/logpoint/hook-version reports, and world
/// connections.
/// [`crate::EditorHost`] implements this interface for duplex editors.
pub trait Host: 'static {
    /// Asynchronous document provider for programs.
    type Provider: AsyncResourceProvider + 'static;

    /// Creates a document provider that resolves imports with `resolution`.
    fn provider(&self, resolution: PathResolution) -> Self::Provider;

    /// Creates stdin/stdout for the next program.
    fn io(&self) -> Io;

    /// Clock for `wait`, `time`, cooldowns, and isolated worlds. Waits must yield to process pause and termination.
    fn clock(&self) -> Rc<dyn Clock>;

    /// Reports a program stop at `notice`'s location.
    fn report_stop(&self, notice: &StopNotice);

    /// Reports an emitted logpoint.
    fn report_log(&self, message: &LogMessage<'_>);

    /// Reports that Grey Hack's message hook has another version than the one whose messages this runtime implements.
    fn report_hook_version(&self, notice: &HookVersionNotice<'_>);

    /// Returns the world a simulated launch of `seed` runs in, or the failure that refuses the launch. The default
    /// refuses with [`LaunchFailure::Unavailable`].
    fn world(&self, _seed: &str) -> WorldFuture {
        Box::pin(async { Err(LaunchFailure::Unavailable) })
    }

    /// Completes on host-initiated runtime shutdown. The default never completes, so shutdown otherwise requires all
    /// [`crate::Controller`] handles to be dropped.
    fn close_event(&self) -> impl Future<Output = ()> + 'static {
        pending()
    }
}

/// Program stdout and stdin.
pub struct Io {
    pub stdout: Rc<dyn Stdout>,
    pub stdin: Rc<dyn Stdin>,
}
