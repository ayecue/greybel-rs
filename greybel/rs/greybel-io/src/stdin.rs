use std::future::Future;
use std::io;
use std::pin::Pin;

use crate::types::{Echo, Key};

pub type InputFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>>>>;

/// The key events since the previous poll, for terminal-extension key capture.
#[derive(Debug, Default)]
pub struct KeyPoll {
    /// The key Grey Hack's `poll_input` returns, whose terminal tracks one key: the latest press since the previous
    /// poll, else the latest pressed key while it is down.
    pub key: Option<Key>,
    pub presses: Vec<Key>,
    /// The keys still down, oldest press first.
    pub pressed_keys: Vec<Key>,
}

pub trait Stdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String>;

    fn read_key(&self, prompt: &str) -> InputFuture<Key>;

    fn try_read_key(&self, prompt: &str) -> InputFuture<Option<Key>> {
        let _ = prompt;

        Box::pin(async { Ok(None) })
    }

    /// Every press since the previous poll, not only the latest one as `try_read_key` returns.
    fn try_read_keys(&self, prompt: &str) -> InputFuture<KeyPoll> {
        let key = self.try_read_key(prompt);

        Box::pin(async move {
            let key = key.await?;

            Ok(KeyPoll {
                key,
                presses: key.into_iter().collect(),
                pressed_keys: Vec::new(),
            })
        })
    }

    /// The response to a terminal-extension request prompt, to which the terminal responds without showing the prompt;
    /// `None` for a prompt it shows, which also ends the snapshots of `read_snapshot`.
    fn respond_to_prompt(&self, prompt: &str) -> Option<String> {
        let _ = prompt;

        None
    }

    /// What `poll_input` reads while the terminal writes snapshots into the program's input, as Greybel's terminal
    /// extension does from `Hello` on; `None` for plain keys.
    fn read_snapshot(&self) -> Option<InputFuture<String>> {
        None
    }
}
