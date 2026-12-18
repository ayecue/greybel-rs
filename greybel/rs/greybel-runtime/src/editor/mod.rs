mod router;

use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, Driver, Transport};
use greybel_documents::PathResolution;
use greybel_documents_host_provider::HostProvider;
use greybel_documents_host_provider::protocol::Server;
use greybel_interpreter::{Clock, Stdout};
use greybel_io::Io;
use greybel_io_web::protocol::{Program, ProgramStart};
use greybel_io_web::{PageGuiChannel, PageScreen, PageStdin, PageStdout};
use greyscript_intrinsics::ServerConnection;
use router::RunnerHandler;

use crate::protocol::{
    BreakpointReport, BreakpointResolution, GameWindowCover, HookVersionNotice, LaunchFailure,
    LogMessage, ProfileReport, Runner, RunnerRouter as _, StopNotice,
};
use crate::runtime::{Host, Runtime};
use crate::world::{LaunchWorld, WorldFactory, WorldFuture};

pub struct EditorHost<D: Driver> {
    runner: Channel<Runner, D>,
    program: Channel<Program, D>,
    gui: PageGuiChannel<D>,
    server: Channel<Server, D>,
    world: Option<ServerConnection>,
    worlds: Option<Rc<dyn WorldFactory<D::Scheduler>>>,
}

impl<D: Driver> Runtime<EditorHost<D>> {
    #[must_use]
    pub fn new(transport: &Transport<D>) -> Self {
        Self::from_transport(transport, None, None)
    }

    #[must_use]
    pub fn with_world(transport: &Transport<D>, world: ServerConnection) -> Self {
        Self::from_transport(transport, Some(world), None)
    }

    #[must_use]
    pub fn with_world_factory(
        transport: &Transport<D>,
        worlds: Rc<dyn WorldFactory<D::Scheduler>>,
    ) -> Self {
        Self::from_transport(transport, None, Some(worlds))
    }

    fn from_transport(
        transport: &Transport<D>,
        world: Option<ServerConnection>,
        worlds: Option<Rc<dyn WorldFactory<D::Scheduler>>>,
    ) -> Self {
        let program = Channel::new(transport, ChannelOptions::default());
        let host = EditorHost {
            runner: Channel::new(transport, ChannelOptions::default()),
            gui: PageGuiChannel::new(&program),
            program,
            server: Channel::new(transport, ChannelOptions::default()),
            world,
            worlds,
        };
        let runner = host.runner.clone();
        let (runtime, controller) = Self::with_host(host);

        RunnerHandler(controller).attach(&runner);

        runtime
    }
}

impl<D: Driver> Host for EditorHost<D> {
    type Provider = HostProvider<D>;

    fn provider(&self, resolution: PathResolution) -> HostProvider<D> {
        HostProvider::new(self.server.clone(), resolution)
    }

    fn io(&self, key_release_delay: Duration) -> Io {
        let stdout: Rc<dyn Stdout> = Rc::new(PageStdout::new(
            PageScreen::new(&self.program),
            self.program.driver().scheduler().clone(),
        ));
        let stdin = Rc::new(
            PageStdin::new(&self.program, Rc::clone(&stdout))
                .with_key_release_delay(key_release_delay),
        );

        Io {
            stdout,
            stdin,
            gui: self.gui.start(),
        }
    }

    fn report_program_start(&self) {
        let _ = self.program.send(&ProgramStart {});
    }

    fn clock(&self) -> Rc<dyn Clock> {
        Rc::new(self.runner.driver().scheduler().clone())
    }

    fn create_world(&self, seed: &str) -> WorldFuture {
        if let Some(world) = &self.world {
            let world = LaunchWorld::new(world.clone());

            return Box::pin(async move { Ok(world) });
        }

        let generation = self.worlds.as_ref().map(|worlds| {
            worlds.create(seed, self.clock(), self.runner.driver().scheduler().clone())
        });

        Box::pin(async move {
            match generation {
                Some(generation) => Ok(generation.await),
                None => Err(LaunchFailure::Unavailable),
            }
        })
    }

    fn report_stop(&self, notice: &StopNotice) {
        let _ = self.runner.send(notice);
    }

    fn report_log(&self, message: &LogMessage<'_>) {
        let _ = self.runner.send(message);
    }

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        let _ = self.runner.send(notice);
    }

    fn report_profile(&self, report: &ProfileReport<'_>) {
        let _ = self.runner.send(report);
    }

    fn report_breakpoint_resolution(&self, resolution: &BreakpointResolution<'_>) {
        let _ = self.runner.send(resolution);
    }

    fn report_breakpoints(&self, report: &BreakpointReport<'_>) {
        let _ = self.runner.send(report);
    }

    fn report_game_window_cover(&self, cover: &GameWindowCover) {
        let _ = self.runner.send(cover);
    }

    fn close_event(&self) -> impl Future<Output = ()> + 'static {
        let close_event = self.runner.close_event();

        async move {
            close_event.await;
        }
    }
}
