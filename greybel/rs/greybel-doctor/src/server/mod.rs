mod failure;
mod game;
mod router;
mod work;

use std::io;
use std::path::PathBuf;

use duplex_core::{Channel, ChannelOptions, Driver, Transport};
use duplex_driver_process::HandlerThread;
use duplex_tokio::LocalCaller;
use router::CheckerHandler;
use work::DoctorWork;

use crate::protocol::{Checker, CheckerRouter as _};

#[derive(Debug, Clone)]
pub struct ServerOptions {
    pub version: String,
    pub program_folder: PathBuf,
}

pub struct DoctorServer<D: Driver> {
    channel: Channel<Checker, D>,
}

impl<D: Driver> DoctorServer<D> {
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    pub fn new(transport: &Transport<D>, options: ServerOptions) -> io::Result<Self> {
        let channel = Channel::new(transport, ChannelOptions::default());
        let progress = LocalCaller::serve(channel.clone());
        let thread =
            HandlerThread::start("greybel-doctor", move || DoctorWork::new(options, progress))?;

        CheckerHandler { thread }.attach(&channel);

        Ok(Self { channel })
    }

    pub async fn serve(self) {
        self.channel.close_event().await;
    }
}
