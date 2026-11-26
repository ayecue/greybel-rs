use std::future::{Future, ready};
use std::io::{self, BufRead, IsTerminal, Write};
use std::rc::Rc;
use std::sync::Arc;

use greybel_io::{Echo, InputFuture, Key, PrintOptions, Stdin, Stdout};
use tokio::sync::oneshot;

use crate::keyboard::{Keyboard, Press, RawMode};

const INTERRUPT_EXIT_CODE: i32 = 130;
const MASK: &str = "*";
const UNMASK: &str = "\x08 \x08";

/// Reads program input from the terminal. Each read runs on a dedicated thread so the program's event loop and
/// protocol connections continue while the user types.
pub struct TerminalStdin {
    stdout: Rc<dyn Stdout>,
    reader: TerminalReader,
}

impl TerminalStdin {
    pub fn new(stdout: Rc<dyn Stdout>) -> Self {
        Self {
            stdout,
            reader: TerminalReader::default(),
        }
    }

    fn prompt(&self, prompt: &str) {
        if !prompt.is_empty() {
            self.stdout.print(prompt, PrintOptions::OPEN_LINE);
        }

        self.stdout.flush();
    }

    fn in_thread<T: Send + 'static>(
        read: impl FnOnce() -> io::Result<T> + Send + 'static,
    ) -> impl Future<Output = io::Result<T>> {
        let (sender, receiver) = oneshot::channel();

        std::thread::spawn(move || {
            let _ = sender.send(read());
        });

        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err(io::Error::other("the terminal read ended")))
        }
    }

    fn poll(&self) -> io::Result<Option<Key>> {
        if !io::stdin().is_terminal() {
            return Ok(None);
        }

        let raw = self.reader.keyboard.raw()?;
        let press = RawMode::poll()?;

        drop(raw);

        match press {
            Some(Press::Key(key)) => Ok(Some(key)),
            Some(Press::Interrupt) => TerminalReader::interrupt(),
            None => Ok(None),
        }
    }
}

/// The blocking terminal reads of [`TerminalStdin`] with its keyboard, which run on a thread of their own.
#[derive(Clone, Default)]
struct TerminalReader {
    keyboard: Arc<Keyboard>,
}

impl TerminalReader {
    /// Ends the process as Ctrl+C does.
    fn interrupt() -> ! {
        let _ = io::stdout().flush();

        std::process::exit(INTERRUPT_EXIT_CODE)
    }

    /// Reads a line in cooked mode, without its line break.
    fn read_cooked_line() -> io::Result<String> {
        let mut line = String::new();

        io::stdin().lock().read_line(&mut line)?;

        let len = line.trim_end_matches(['\r', '\n']).len();

        line.truncate(len);

        Ok(line)
    }

    /// Reads a line; returns whether it was read unechoed in raw mode, which ends without a line break.
    fn line(&self, echo: Echo) -> io::Result<(String, bool)> {
        match echo {
            Echo::Masked | Echo::Hidden if io::stdin().is_terminal() => {
                self.unechoed_line(echo).map(|line| (line, true))
            }
            _ => Self::read_cooked_line().map(|line| (line, false)),
        }
    }

    fn key(&self) -> io::Result<Key> {
        if !io::stdin().is_terminal() {
            return Ok(Self::read_cooked_line()?
                .chars()
                .next()
                .map_or(Key::Enter, Key::Char));
        }

        let raw = self.keyboard.raw()?;
        let press = RawMode::next()?;

        drop(raw);

        match press {
            Press::Key(key) => Ok(key),
            Press::Interrupt => Self::interrupt(),
        }
    }

    /// Reads a raw-mode line. Masked `echo` displays `*` per typed character; hidden input displays nothing.
    fn unechoed_line(&self, echo: Echo) -> io::Result<String> {
        let masked = echo == Echo::Masked;
        let mut line = String::new();
        let raw = self.keyboard.raw()?;

        loop {
            match RawMode::next()? {
                Press::Key(Key::Enter) => break,
                Press::Key(Key::Char(char)) => {
                    line.push(char);
                    if masked {
                        Self::echo(MASK);
                    }
                }
                Press::Key(Key::Backspace) => {
                    if line.pop().is_some() && masked {
                        Self::echo(UNMASK);
                    }
                }
                Press::Key(_) => {}
                Press::Interrupt => {
                    drop(raw);
                    Self::interrupt();
                }
            }
        }

        drop(raw);

        Ok(line)
    }

    fn echo(text: &str) {
        let mut stdout = io::stdout();

        let _ = stdout.write_all(text.as_bytes());
        let _ = stdout.flush();
    }
}

impl Stdin for TerminalStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.prompt(prompt);

        let reader = self.reader.clone();
        let stdout = Rc::clone(&self.stdout);
        let read = Self::in_thread(move || reader.line(echo));

        Box::pin(async move {
            let (line, is_raw_line) = read.await?;

            if is_raw_line {
                stdout.print("", PrintOptions::default());
            }

            Ok(line)
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.prompt(prompt);

        let reader = self.reader.clone();

        Box::pin(Self::in_thread(move || reader.key()))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        Box::pin(ready(self.poll()))
    }
}
