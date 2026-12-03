use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use duplex_core::{Channel, ChannelOptions, Driver, ErrorCode};
use duplex_driver_stdio::StreamDriver;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{Notify, mpsc};
use tokio::task::LocalSet;

use super::StartError;
use super::event::{EVENTS, Event, LoadFailure, LogLevel};
use super::frame::FrameTable;
use super::renderer_process::{RendererChild, RendererProcess};
use crate::protocol::Delivery;
use crate::protocol::bridge::{Bridge as BridgePeer, BridgeNotification};

enum Request {
    Delivery(Delivery<BridgePeer>),
    Stop(std::sync::mpsc::SyncSender<()>),
}

/// The renderer process, owned by a connection thread that ends it on `stop` and reports its exit.
pub struct Connection {
    requests: mpsc::UnboundedSender<Request>,
    active: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Connection {
    const START_TIMEOUT: Duration = Duration::from_secs(20);
    /// After this, the renderer is killed: a page's script may block it.
    const STOP_TIMEOUT: Duration = Duration::from_secs(2);

    /// Starts the renderer of the plugin folder `folder` and sends it `deliveries` once it is ready.
    pub fn open(
        folder: &Path,
        frames: Arc<FrameTable>,
        deliveries: Vec<Delivery<BridgePeer>>,
    ) -> Result<Self, StartError> {
        let (requests, request_receiver) = mpsc::unbounded_channel();
        let (status_sender, status) = std::sync::mpsc::sync_channel(1);
        let active = Arc::new(AtomicBool::new(false));
        let folder = folder.to_owned();
        let thread_active = Arc::clone(&active);
        let thread = std::thread::Builder::new()
            .name("greyhack-browser".to_owned())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    let _ = status_sender.send(Err(StartError::Runtime));

                    return;
                };
                let session = Session {
                    folder,
                    frames,
                    active: thread_active,
                };

                LocalSet::new().block_on(
                    &runtime,
                    session.run(deliveries, request_receiver, status_sender),
                );
            })
            .map_err(StartError::Thread)?;
        let connection = Self {
            requests,
            active,
            thread: Some(thread),
        };

        match status.recv() {
            Ok(Ok(())) => Ok(connection),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(StartError::Runtime),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    /// False once the renderer has exited.
    pub fn send(&self, delivery: Delivery<BridgePeer>) -> bool {
        self.is_active() && self.requests.send(Request::Delivery(delivery)).is_ok()
    }

    pub fn stop(mut self) {
        let (reply, acknowledgement) = std::sync::mpsc::sync_channel(1);
        let thread = self.thread.take();

        if self.requests.send(Request::Stop(reply)).is_ok()
            && acknowledgement
                .recv_timeout(Self::STOP_TIMEOUT * 2)
                .is_err()
        {
            return;
        }

        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    /// Joins the connection thread of a renderer that exited.
    pub fn close(mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Session {
    folder: PathBuf,
    frames: Arc<FrameTable>,
    active: Arc<AtomicBool>,
}

impl Session {
    async fn run(
        self,
        deliveries: Vec<Delivery<BridgePeer>>,
        mut requests: mpsc::UnboundedReceiver<Request>,
        status: std::sync::mpsc::SyncSender<Result<(), StartError>>,
    ) {
        let RendererProcess {
            mut child,
            stdin,
            stdout,
            stderr,
        } = match RendererProcess::spawn(&self.folder) {
            Ok(process) => process,
            Err(error) => {
                let _ = status.send(Err(StartError::Spawn(error)));

                return;
            }
        };
        let transport = StreamDriver::create_named_transport("renderer", stdout, stdin);
        let channel = Channel::<BridgePeer, _>::new(&transport, ChannelOptions::default());
        let ready = Rc::new(Notify::new());
        let is_ready = Rc::new(Cell::new(false));

        tokio::task::spawn_local(log_stderr(stderr));
        BridgeNotification::attach(&channel, {
            let frames = Arc::clone(&self.frames);
            let ready = Rc::clone(&ready);
            let is_ready = Rc::clone(&is_ready);

            move |notification| {
                if matches!(notification, BridgeNotification::Ready(_)) {
                    is_ready.set(true);
                    ready.notify_one();
                } else {
                    receive(notification, &frames);
                }
            }
        });

        tokio::select! {
            () = ready.notified(), if !is_ready.get() => {}
            exit = child.wait() => {
                let _ = status.send(Err(StartError::Exit(exit.ok().and_then(|exit| exit.code()))));

                return;
            }
            () = tokio::time::sleep(Connection::START_TIMEOUT) => {
                let _ = child.kill().await;
                let _ = status.send(Err(StartError::Timeout));

                return;
            }
        }

        self.active.store(true, Ordering::SeqCst);

        let _ = status.send(Ok(()));

        for delivery in deliveries {
            delivery.send(&channel);
        }

        let mut close = pin!(channel.close_event());

        loop {
            tokio::select! {
                request = requests.recv() => match request {
                    Some(Request::Delivery(delivery)) => {
                        delivery.send(&channel);
                    }
                    Some(Request::Stop(reply)) => {
                        self.end(&channel, &mut child).await;

                        let _ = reply.send(());

                        return;
                    }
                    None => {
                        self.end(&channel, &mut child).await;

                        return;
                    }
                },
                exit = child.wait() => {
                    self.report_exit(exit.ok().and_then(|exit| exit.code()));

                    return;
                }
                _ = &mut close => {
                    let _ = tokio::time::timeout(Connection::STOP_TIMEOUT, child.wait()).await;
                    let _ = child.kill().await;

                    self.report_exit(child.try_wait().ok().flatten().and_then(|exit| exit.code()));

                    return;
                }
            }
        }
    }

    async fn end<D: Driver>(&self, channel: &Channel<BridgePeer, D>, child: &mut RendererChild) {
        self.active.store(false, Ordering::SeqCst);
        channel.close(ErrorCode::ClosedChannel);

        if tokio::time::timeout(Connection::STOP_TIMEOUT, child.wait())
            .await
            .is_err()
        {
            EVENTS.log(
                LogLevel::Warning,
                "the renderer did not exit in time and was killed",
            );

            let _ = child.kill().await;
        }

        self.frames.clear();
    }

    fn report_exit(&self, code: Option<i32>) {
        self.active.store(false, Ordering::SeqCst);
        self.frames.clear();
        EVENTS.push(Event::Exit { code });
    }
}

fn receive(notification: BridgeNotification, frames: &FrameTable) {
    match notification {
        BridgeNotification::Ready(_) => {}
        BridgeNotification::Command(message) => EVENTS.push(Event::Command {
            view: message.view,
            name: message.name.into_owned(),
            argument: message.argument.into_owned(),
            trusted_input: message.trusted_input,
        }),
        BridgeNotification::Console(message) => EVENTS.push(Event::Console {
            view: message.view,
            level: message.level,
            message: message.message.into_owned(),
            source: message.source.into_owned(),
            line: message.line,
            column: message.column,
        }),
        BridgeNotification::Cursor(message) => EVENTS.push(Event::Cursor {
            view: message.view,
            cursor: message.cursor,
        }),
        BridgeNotification::Load(message) => EVENTS.push(Event::Load {
            view: message.view,
            stage: message.stage,
            url: message.url.into_owned(),
            failure: message.failure.map(|failure| LoadFailure {
                code: failure.code,
                description: failure.description,
                domain: failure.domain,
            }),
        }),
        BridgeNotification::Log(message) => EVENTS.log(message.level, message.message.into_owned()),
        BridgeNotification::Clipboard(message) => EVENTS.push(Event::Clipboard {
            view: message.view,
            operation: message.operation,
            text: message.text.into_owned(),
        }),
        BridgeNotification::Frame(message) => {
            frames.store(
                message.view,
                message.width,
                message.height,
                message.pixels.0,
            );
        }
    }
}

/// The renderer's errors before the protocol starts, such as Ultralight load failures.
async fn log_stderr(stderr: impl tokio::io::AsyncRead + Unpin) {
    let mut lines = BufReader::new(stderr).lines();

    while let Ok(Some(line)) = lines.next_line().await {
        EVENTS.log(LogLevel::Error, format!("renderer: {line}"));
    }
}
