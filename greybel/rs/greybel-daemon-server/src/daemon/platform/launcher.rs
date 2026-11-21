use std::path::PathBuf;

use duplex_core::{Driver, Transport};
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::future::LocalBoxFuture;

use crate::protocol::server::{StartFailure, TaskDescription};

/// Finds and starts the programs of tasks, and connects to the programs that are services.
pub trait ProgramLauncher {
    /// Driver of the transports to programs.
    type Driver: Driver;

    /// The program `task` names.
    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>>;

    /// Starts `program` for task `task` of `description`, connected to the services of `services`.
    ///
    /// # Errors
    ///
    /// Returns why the program couldn't start.
    fn launch(
        &self,
        task: u64,
        program: &ProgramLocation,
        description: &TaskDescription,
        services: &[ServiceLink],
    ) -> Result<ProgramInstance<Self::Driver>, StartFailure>;

    /// Whether a program ends itself when the daemon requests it to stop; the daemon ends the others at once. A process
    /// exits, while a web worker continues until it is terminated.
    fn ends_on_request(&self) -> bool {
        true
    }

    /// A connection to the service of task `task`, which accepts connections at `endpoint`, or, without one, those the
    /// daemon passes it.
    fn connect_service<'a>(
        &'a self,
        task: u64,
        endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<Transport<Self::Driver>, String>>;
}

/// A program to start and the version of the toolchain it is from.
pub struct ProgramLocation {
    /// The program's file, or for a web worker its script.
    pub path: PathBuf,
    pub toolchain_version: Option<String>,
}

/// A service a task's program connects to: the service's task and the channel of the protocol it speaks with it.
#[derive(Clone, Copy, Debug)]
pub struct ServiceLink {
    pub service: u64,
    pub channel: u32,
}

/// A started program.
pub struct ProgramInstance<D: Driver> {
    /// Process id of a process.
    pub pid: Option<u32>,
    /// Transport of the program's duplex channels, for a [`crate::protocol::server::Stdio::Protocol`] program.
    pub transport: Option<Transport<D>>,
    /// The lines the program prints.
    pub text: UnboundedReceiver<TextLine>,
    /// Completes when the program ends.
    pub end: LocalBoxFuture<'static, ProgramEnd>,
    /// Ends the program at once, with the programs it started.
    pub kill: Box<dyn FnOnce()>,
}

/// A line a program printed.
pub struct TextLine {
    pub stream: TextStream,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStream {
    /// Standard output of a text program.
    Output,
    /// Standard error.
    Log,
}

/// How a program ended.
pub enum ProgramEnd {
    /// It exited, with its exit code when it had one.
    Exit { code: Option<i32> },
    /// It ended with an error instead of an exit code, such as a web worker that failed or a process the daemon
    /// couldn't wait for.
    Failure { message: String },
}
