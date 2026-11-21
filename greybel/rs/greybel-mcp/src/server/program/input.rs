use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use greybel_io::{Echo, Key};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::KeyPress;

/// What a program reads: preset lines and timed keys, and, for an interactive program, input requested once those
/// run out.
pub struct ProgramInput {
    lines: RefCell<VecDeque<String>>,
    keys: RefCell<VecDeque<KeyPress>>,
    /// When the program started; key press times count from it.
    start: Cell<Instant>,
    requests: Option<mpsc::UnboundedSender<InputRequest>>,
}

/// What a waiting `user_input` call reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// A line, shown as typed, masked or hidden.
    Line(Echo),
    /// One key press: `user_input` with its any-key argument.
    Key,
}

#[derive(Debug, Clone)]
pub enum InputReply {
    Line(String),
    Key(Key),
}

/// A program waiting for input that no preset line or key supplies.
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

    /// Ends the read as cancelled input does in the game.
    pub fn cancel(self) {
        let _ = self.reply.send(Err(ProgramInput::exhaustion()));
    }
}

impl ProgramInput {
    /// Input of `lines` and `keys`; with `requests`, a read past them waits for the response to a request sent there.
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

    /// Marks the program's start, from which key press times count.
    pub fn start_now(&self) {
        self.start.set(Instant::now());
    }

    pub fn start(&self) -> Instant {
        self.start.get()
    }

    pub fn add_lines(&self, lines: impl IntoIterator<Item = String>) {
        self.lines.borrow_mut().extend(lines);
    }

    /// Presses `key` now, for `poll_input` and any-key reads.
    pub fn press(&self, key: Key) {
        self.keys.borrow_mut().push_back(KeyPress {
            at: self.start.get().elapsed(),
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

    /// The keys pressed by now, oldest first, removed from the queue.
    pub fn drain_due_keys(&self, elapsed: Duration) -> Vec<KeyPress> {
        let mut keys = self.keys.borrow_mut();
        let mut presses = Vec::new();

        while keys.front().is_some_and(|press| press.at <= elapsed) {
            presses.extend(keys.pop_front());
        }

        presses
    }

    /// Requests input of `kind` after `prompt` from the session; `None` for a program without one.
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
    pub fn exhaustion() -> io::Error {
        io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "The program reads more input than it was given.",
        )
    }
}
