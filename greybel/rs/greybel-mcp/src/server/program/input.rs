use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use greybel_io::{Echo, Key};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::{KeyClockStart, KeyDeliveryLog, KeyPress, KeySchedule, PollKeyPress};

pub struct ProgramInput {
    lines: RefCell<VecDeque<String>>,
    keys: RefCell<VecDeque<KeyPress>>,
    poll_keys: Vec<PollKeyPress>,
    poll_number: Cell<u32>,
    start: Cell<Instant>,
    program_start: Cell<Option<Instant>>,
    is_clock_running: Cell<bool>,
    clock_start_text: Option<String>,
    output_start: tokio::sync::Notify,
    requests: Option<mpsc::UnboundedSender<InputRequest>>,
    deliveries: RefCell<KeyDeliveryLog>,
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
        keys: KeySchedule,
        requests: Option<mpsc::UnboundedSender<InputRequest>>,
    ) -> Self {
        Self {
            lines: RefCell::new(lines.into()),
            keys: RefCell::new(keys.presses.into()),
            poll_keys: keys.poll_presses,
            poll_number: Cell::new(0),
            start: Cell::new(Instant::now()),
            program_start: Cell::new(None),
            is_clock_running: Cell::new(keys.clock_start == KeyClockStart::ProgramStart),
            clock_start_text: match keys.clock_start {
                KeyClockStart::OutputText(text) => Some(text),
                KeyClockStart::ProgramStart | KeyClockStart::FirstOutput => None,
            },
            output_start: tokio::sync::Notify::new(),
            requests,
            deliveries: RefCell::new(KeyDeliveryLog::default()),
        }
    }

    /// Records a key a keyboard-reading `poll_input` call returned, at the current poll number.
    pub fn record_poll_key(&self, key: Key, frame: Option<usize>) {
        self.deliveries.borrow_mut().record_poll(
            key,
            self.start.get().elapsed(),
            self.poll_number.get(),
            frame,
        );
    }

    /// Records a key an any-key `user_input` call returned.
    pub fn record_read_key(&self, key: Key, frame: Option<usize>) {
        self.deliveries
            .borrow_mut()
            .record_read(key, self.start.get().elapsed(), frame);
    }

    pub fn format_deliveries(&self) -> Option<String> {
        self.deliveries.borrow().format()
    }

    pub fn start_now(&self) {
        self.start.set(Instant::now());
    }

    pub fn start(&self) -> Instant {
        self.start.get()
    }

    /// Records that the runtime started the program, after it prepared the world and wrote the assets.
    pub fn report_program_start(&self) {
        self.program_start.set(Some(Instant::now()));
        self.start_now();
    }

    pub fn program_start(&self) -> Option<Instant> {
        self.program_start.get()
    }

    /// Starts the key clock at the program's first output, or the first after which `terminal_text` contains the
    /// start text, when key times count from it.
    pub fn report_output(&self, terminal_text: impl FnOnce() -> String) {
        if self.is_clock_running.get() {
            return;
        }

        if let Some(text) = &self.clock_start_text
            && !terminal_text().contains(text.as_str())
        {
            return;
        }

        self.is_clock_running.set(true);
        self.start_now();
        self.output_start.notify_waiters();
    }

    pub fn is_clock_running(&self) -> bool {
        self.is_clock_running.get()
    }

    pub async fn await_clock_start(&self) {
        if !self.is_clock_running.get() {
            self.output_start.notified().await;
        }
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

    /// Counts a `poll_input` call that reads the keyboard and returns the key scheduled for it by poll number; a later
    /// entry wins when several cover the same poll.
    pub fn read_poll_key(&self) -> Option<Key> {
        let poll = self.poll_number.get() + 1;

        self.poll_number.set(poll);

        self.poll_keys
            .iter()
            .rev()
            .find(|press| press.contains(poll))
            .map(|press| press.key)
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
