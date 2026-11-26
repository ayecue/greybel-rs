use std::io::{self, BufRead, Write};

use tokio::sync::oneshot;

/// A line of this process's terminal that `prompt` requests. An awaited read runs on a thread of its own, so the
/// protocol connections to the runtime run on while the user types.
pub struct TerminalLine {
    prompt: String,
}

impl TerminalLine {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
        }
    }

    /// Prints the prompt and reads a line with its line break; `None` at the end of the input or on a read failure.
    pub async fn read(&self) -> Option<String> {
        self.print_prompt();

        let (sender, receiver) = oneshot::channel();

        std::thread::spawn(move || {
            let mut line = String::new();
            let read = match io::stdin().lock().read_line(&mut line) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(line),
            };

            let _ = sender.send(read);
        });

        receiver.await.ok().flatten()
    }

    /// Reads a line as [`Self::read`] does, without the spaces around it, such as a debugger command.
    pub async fn read_command(&self) -> Option<String> {
        self.read().await.map(|line| line.trim().to_owned())
    }

    /// Prints the prompt and reads a line on this thread, split into its whitespace-separated words, before a program
    /// runs.
    ///
    /// # Errors
    ///
    /// Returns why the terminal couldn't be read.
    pub fn read_words(&self) -> io::Result<Vec<String>> {
        self.print_prompt();

        let mut line = String::new();

        io::stdin().lock().read_line(&mut line)?;

        Ok(line.split_whitespace().map(ToOwned::to_owned).collect())
    }

    fn print_prompt(&self) {
        print!("{}", self.prompt);

        let _ = io::stdout().flush();
    }
}
