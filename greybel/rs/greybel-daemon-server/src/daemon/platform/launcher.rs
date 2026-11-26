use std::path::PathBuf;

use duplex_core::{Driver, Transport};
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::future::LocalBoxFuture;

use crate::protocol::server::{StartFailure, TaskDescription};

pub trait ProgramLauncher {
    type Driver: Driver;

    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>>;

    fn launch(
        &self,
        task: u64,
        program: &ProgramLocation,
        description: &TaskDescription,
        services: &[ServiceLink],
    ) -> Result<ProgramInstance<Self::Driver>, StartFailure>;

    /// Whether a program ends itself on a stop request; the daemon kills the others. A process exits, while a web
    /// worker continues until it is terminated.
    fn has_graceful_stop(&self) -> bool {
        true
    }

    /// Without `endpoint`, the service accepts the connections the daemon passes it.
    fn connect_service<'a>(
        &'a self,
        task: u64,
        endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<Transport<Self::Driver>, String>>;
}

pub struct ProgramLocation {
    pub path: PathBuf,
    pub toolchain_version: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ServiceLink {
    pub service: u64,
    pub channel: u32,
}

pub struct ProgramInstance<D: Driver> {
    pub pid: Option<u32>,
    pub transport: Option<Transport<D>>,
    pub text: UnboundedReceiver<TextLine>,
    pub end: LocalBoxFuture<'static, ProgramEnd>,
    /// Also ends the programs it started.
    pub kill_callback: Box<dyn FnOnce()>,
}

pub struct TextLine {
    pub stream: TextStream,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStream {
    Output,
    Log,
}

pub enum ProgramEnd {
    Exit { code: Option<i32> },
    Failure { message: String },
}
