mod command;
mod event;
mod frame;
mod page;
mod worker;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

pub use command::{Command, KeyAction, MouseAction, MouseButton, ScrollUnit};
pub use event::{EVENTS, Event, EventQueue, LoadFailure, LoadStage, LogLevel};
pub use frame::{FrameCopy, FrameTable};
pub use page::Page;
use worker::Worker;

use crate::security::ViewToken;
use crate::ultralight::{LoadError, Ultralight};

static SERVICE: Mutex<Option<Service>> = Mutex::new(None);

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the browser is already active")]
    Active,
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error("Ultralight created no renderer")]
    Renderer,
    #[error("the render thread did not start: {0}")]
    Thread(std::io::Error),
}

/// The browser: a render thread that owns Ultralight's renderer, and the frames it renders.
///
/// Ultralight supports one renderer per process, which crashes its thread on exit once destroyed. The render thread
/// and its renderer therefore live until the process ends; stopping destroys the views and pauses rendering.
pub struct Service {
    commands: Sender<Command>,
    frames: Arc<FrameTable>,
    next_view: AtomicU32,
    active: bool,
}

impl Service {
    /// Loads Ultralight from the plugin folder `folder` and starts rendering, creating the render thread on the first
    /// start.
    pub fn start(folder: PathBuf) -> Result<(), StartError> {
        let mut service = Self::lock();

        match service.as_mut() {
            Some(service) if service.active => Err(StartError::Active),
            Some(service) => {
                Ultralight::load(&folder)?;
                EVENTS.clear();
                service.active = true;

                Ok(())
            }
            None => {
                *service = Some(Self::create(folder)?);

                Ok(())
            }
        }
    }

    /// Destroys every view and pauses rendering; returns after the render thread destroys the views.
    pub fn stop() {
        let mut service = Self::lock();
        let Some(service) = service.as_mut().filter(|service| service.active) else {
            return;
        };
        let (reply, acknowledgement) = mpsc::sync_channel(1);

        service.active = false;

        if service.commands.send(Command::Pause { reply }).is_ok() {
            let _ = acknowledgement.recv();
        }
    }

    pub fn is_active() -> bool {
        Self::lock().as_ref().is_some_and(|service| service.active)
    }

    /// Sends `command` to the render thread; false if the browser is not active.
    pub fn send(command: Command) -> bool {
        Self::lock()
            .as_ref()
            .filter(|service| service.active)
            .is_some_and(|service| service.commands.send(command).is_ok())
    }

    /// Creates a view and returns its id and token, or `None` if the browser is not active.
    pub fn create_view(width: u32, height: u32) -> Option<(u32, ViewToken)> {
        let service = Self::lock();
        let service = service.as_ref().filter(|service| service.active)?;
        let token = ViewToken::generate()
            .inspect_err(|error| EVENTS.log(LogLevel::Error, format!("no view token: {error}")))
            .ok()?;
        let view = service.next_view.fetch_add(1, Ordering::Relaxed);

        service
            .commands
            .send(Command::CreateView {
                view,
                width,
                height,
                token: token.clone(),
            })
            .ok()?;

        Some((view, token))
    }

    /// Copies the view's newest frame, see [`FrameTable::copy`].
    pub fn copy_frame(
        view: u32,
        destination: &mut [u8],
        width: u32,
        height: u32,
    ) -> (FrameCopy, u32, u32) {
        let frames = Self::lock()
            .as_ref()
            .map(|service| Arc::clone(&service.frames));

        match frames {
            Some(frames) => frames.copy(view, destination, width, height),
            None => (FrameCopy::UnknownView, 0, 0),
        }
    }

    fn create(folder: PathBuf) -> Result<Self, StartError> {
        let ultralight = Ultralight::load(&folder)?;

        EVENTS.clear();

        let frames = Arc::new(FrameTable::new());
        let (commands, receiver) = mpsc::channel();
        let (status_sender, status) = mpsc::sync_channel(1);
        let worker_frames = Arc::clone(&frames);

        std::thread::Builder::new()
            .name("greyhack-browser".to_owned())
            .spawn(move || {
                let worker = Worker::create(ultralight, folder, worker_frames);
                let has_renderer = worker.has_renderer();

                let _ = status_sender.send(has_renderer);

                if has_renderer {
                    worker.run(&receiver);
                }
            })
            .map_err(StartError::Thread)?;

        if status.recv() != Ok(true) {
            return Err(StartError::Renderer);
        }

        Ok(Self {
            commands,
            frames,
            next_view: AtomicU32::new(1),
            active: true,
        })
    }

    fn lock() -> std::sync::MutexGuard<'static, Option<Self>> {
        SERVICE.lock().unwrap_or_else(|error| error.into_inner())
    }
}
