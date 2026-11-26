use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use greybel_io::{Echo, Key};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::KeyPress;

pub struct ProgramInput {
    lines: RefCell<VecDeque<String>>,
    keys: RefCell<VecDeque<KeyPress>>,
    start: Cell<Instant>,
    requests: Option<mpsc::UnboundedSender<InputRequest>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Line(Echo),
    Key,
}

#[derive(Debug, Clone)]
pub enum InputReply {
    Line(String),
    Key(Key),
}

#[derive(Debug)]
pub struct InputRequest {
    pub prompt: String,
    pub kind: InputKind,
    reply: oneshot::Sender<io::Result<InputReply>>,
}

impl InputRequest {
    pub fn respond(self, reply: InputReply) {
        let _ = self.reply.send(Ok(reply));
    }

    pub fn cancel(self) {
        let _ = self
            .reply
            .send(Err(ProgramInput::create_exhaustion_error()));
    }
}

impl ProgramInput {
    pub fn new(
        lines: Vec<String>,
        keys: Vec<KeyPress>,
        requests: Option<mpsc::UnboundedSender<InputRequest>>,
    ) -> Self {
        Self {
            lines: RefCell::new(lines.into()),
            keys: RefCell::new(keys.into()),
            start: Cell::new(Instant::now()),
            requests,
        }
    }

    pub fn start_now(&self) {
        self.start.set(Instant::now());
    }

    pub fn start(&self) -> Instant {
        self.start.get()
    }

    pub fn add_lines(&self, lines: impl IntoIterator<Item = String>) {
        self.lines.borrow_mut().extend(lines);
    }

    pub fn press(&self, key: Key) {
        self.keys.borrow_mut().push_back(KeyPress {
            time: self.start.get().elapsed(),
            duration: Duration::ZERO,
            key,
        });
    }

    pub fn next_line(&self) -> Option<String> {
        self.lines.borrow_mut().pop_front()
    }

    pub fn next_key(&self) -> Option<KeyPress> {
        self.keys.borrow_mut().pop_front()
    }

    pub fn drain_due_keys(&self, elapsed: Duration) -> Vec<KeyPress> {
        let mut keys = self.keys.borrow_mut();
        let mut presses = Vec::new();

        while keys.front().is_some_and(|press| press.time <= elapsed) {
            presses.extend(keys.pop_front());
        }

        presses
    }

    pub fn request(
        &self,
        prompt: &str,
        kind: InputKind,
    ) -> Option<oneshot::Receiver<io::Result<InputReply>>> {
        let requests = self.requests.as_ref()?;
        let (reply, response) = oneshot::channel();

        requests
            .send(InputRequest {
                prompt: prompt.to_owned(),
                kind,
                reply,
            })
            .ok()?;

        Some(response)
    }

    /// The error of a read past the input, which the program's input intrinsic turns into an empty line.
    pub fn create_exhaustion_error() -> io::Error {
        io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "The program reads more input than it was given.",
        )
    }
}
