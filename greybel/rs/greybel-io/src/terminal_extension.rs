use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use greybel_terminal_extension::{CanvasLayer, Command, CommandLine, Response, TerminalSize};

use crate::key_capture::{KeyCapture, TerminalState};
use crate::{BatchSummary, Echo, InputFuture, Io, Key, KeyPoll, PrintOptions, Stdin, Stdout};

/// Grey Hack delivers terminal-extension responses through input; `poll_input` and `user_input` read them before keys.
pub struct TerminalExtension {
    responses: RefCell<VecDeque<String>>,
    size: Cell<TerminalSize>,
    canvas: RefCell<CanvasLayer>,
    key_capture: RefCell<KeyCapture>,
}

struct ExtensionStdout {
    inner: Rc<dyn Stdout>,
    extension: Rc<TerminalExtension>,
}

struct ExtensionStdin {
    inner: Rc<dyn Stdin>,
    extension: Rc<TerminalExtension>,
}

impl TerminalExtension {
    #[must_use]
    pub fn attach(io: Io, size: TerminalSize) -> Io {
        Self::new(size).wrap(io)
    }

    #[must_use]
    pub fn new(size: TerminalSize) -> Rc<Self> {
        Rc::new(Self {
            responses: RefCell::default(),
            size: Cell::new(size),
            canvas: RefCell::default(),
            key_capture: RefCell::default(),
        })
    }

    #[must_use]
    pub fn wrap(self: Rc<Self>, io: Io) -> Io {
        let extension = self;

        Io {
            stdout: Rc::new(ExtensionStdout {
                inner: io.stdout,
                extension: Rc::clone(&extension),
            }),
            stdin: Rc::new(ExtensionStdin {
                inner: io.stdin,
                extension,
            }),
        }
    }

    pub fn resize(&self, size: TerminalSize) {
        self.size.set(size);
    }

    fn respond(&self, text: &str) {
        for line in text.split('\n') {
            let Some(commands) = CommandLine::read_commands(line) else {
                continue;
            };

            for command in commands.into_iter().flatten() {
                self.respond_to(&command);
            }
        }
    }

    fn respond_to(&self, command: &Command) {
        if !matches!(command, Command::Resize { .. })
            && let Err(error) = self.canvas.borrow_mut().apply(command)
        {
            self.key_capture
                .borrow_mut()
                .record_failure(command.name(), error.to_string());
        }

        let size = match *command {
            Command::Hello { request, .. } => {
                self.push_response(&Response::Version {
                    request,
                    version: CommandLine::VERSION,
                });

                return;
            }
            Command::Size { request } => (request, self.size.get()),
            Command::TextSize { request } => {
                (request, self.canvas.borrow().text_size(self.size.get()))
            }
            Command::Resize { width, height } => {
                self.size.set(TerminalSize::new(width, height));

                return;
            }
            Command::KeyCapture { is_active } => {
                self.key_capture.borrow_mut().set_active(is_active);

                return;
            }
            Command::State {
                request,
                acknowledgement,
            } => {
                self.key_capture
                    .borrow_mut()
                    .request_snapshot(request, acknowledgement);

                return;
            }
            _ => return,
        };
        let (request, size) = size;

        self.push_response(&Response::Size {
            request,
            width: size.width,
            height: size.height,
        });
    }

    fn push_response(&self, response: &Response) {
        self.responses
            .borrow_mut()
            .push_back(CommandLine::write_response(response));
    }

    fn take_response(&self) -> Option<String> {
        self.responses.borrow_mut().pop_front()
    }

    fn capture_keys(&self, presses: Vec<String>, pressed_keys: Vec<String>) -> String {
        self.key_capture
            .borrow_mut()
            .poll(presses, pressed_keys, || {
                let canvas = self.canvas.borrow();
                let size = self.size.get();

                TerminalState {
                    size,
                    text_size: canvas.text_size(size),
                    dock: canvas.dock(),
                    memory: u32::try_from(canvas.memory()).unwrap_or(u32::MAX),
                }
            })
    }
}

impl Stdout for ExtensionStdout {
    fn print(&self, text: &str, options: PrintOptions) {
        self.extension.respond(text);
        self.inner.print(text, options);
    }

    fn print_batch(&self, lines: &[String], is_replacement: bool) {
        for line in lines {
            self.extension.respond(line);
        }

        self.inner.print_batch(lines, is_replacement);
    }

    fn clear(&self) {
        self.inner.clear();
    }

    fn flush(&self) {
        self.inner.flush();
    }

    fn flush_if_due(&self) {
        self.inner.flush_if_due();
    }

    fn has_output_batch(&self) -> bool {
        self.inner.has_output_batch()
    }

    fn report_output_batch(&self, summary: BatchSummary) {
        self.inner.report_output_batch(summary);
    }

    fn start_wait(&self) {
        self.inner.start_wait();
    }

    fn finish_wait(&self) {
        self.inner.finish_wait();
    }

    fn use_external_work(&self) {
        self.inner.use_external_work();
    }

    fn report_work(&self, work: Duration) {
        self.inner.report_work(work);
    }

    fn report_output_limit(&self, excess_units: usize) {
        if excess_units > 0 {
            self.extension.key_capture.borrow_mut().record_truncation();
        }

        self.inner.report_output_limit(excess_units);
    }
}

impl Stdin for ExtensionStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.inner.read_line(prompt, echo)
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.inner.read_key(prompt)
    }

    fn try_read_key(&self, prompt: &str) -> InputFuture<Option<Key>> {
        self.inner.try_read_key(prompt)
    }

    fn take_response(&self) -> Option<String> {
        self.extension.take_response()
    }

    fn try_read_keys(&self, prompt: &str) -> InputFuture<KeyPoll> {
        self.inner.try_read_keys(prompt)
    }

    fn is_capturing_keys(&self) -> bool {
        self.extension.key_capture.borrow().is_active()
    }

    fn capture_keys(&self, presses: Vec<String>, pressed_keys: Vec<String>) -> String {
        self.extension.capture_keys(presses, pressed_keys)
    }
}
