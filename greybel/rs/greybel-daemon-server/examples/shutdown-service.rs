use std::cell::Cell;
use std::convert::Infallible;
use std::io;
use std::process::ExitCode;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions, ErrorCode, NextMessage, NextNotification, Responder};
use duplex_driver_process::Worker;
use greybel_daemon_server::protocol::program::{Program, ProgramRouter, Ready, Retain, Stop};
use tokio::sync::Notify;

struct ShutdownService {
    retain_count: Cell<u32>,
    shutdown: Rc<Notify>,
}

impl ProgramRouter for ShutdownService {
    fn handle_stop(&self, _message: Stop, _next: NextNotification<Stop>) {
        self.shutdown.notify_one();
    }

    fn handle_retain(
        &self,
        _message: Retain,
        responder: Responder<bool, Infallible>,
        _next: NextMessage<Retain>,
    ) {
        self.retain_count.set(self.retain_count.get() + 1);

        if self.retain_count.get() == 1 {
            responder.respond(true);
        } else {
            drop(responder);
            self.shutdown.notify_one();
        }
    }
}

fn main() -> ExitCode {
    Worker::new().serve(|transport| async move {
        let channel = Channel::<Program, _>::open(&transport, ChannelOptions::default(), &())
            .map_err(|error| io::Error::other(error.to_string()))?;
        let shutdown = Rc::new(Notify::new());

        ShutdownService {
            retain_count: Cell::new(0),
            shutdown: Rc::clone(&shutdown),
        }
        .attach(&channel);
        channel
            .send(&Ready {
                endpoint: Some(format!("127.0.0.1:{}", std::process::id()).into()),
            })
            .map_err(|error| io::Error::other(error.to_string()))?;
        shutdown.notified().await;
        channel.close(ErrorCode::ClosedChannel);

        Ok::<(), io::Error>(())
    })
}
