use std::future::Future;
use std::io;
use std::pin::Pin;

use crate::types::{Echo, Key};

pub type InputFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>>>>;

/// The key events since the previous poll, for terminal-extension key capture.
#[derive(Debug, Default)]
pub struct KeyPoll {
    pub presses: Vec<Key>,
    pub pressed_key: Option<Key>,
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
            Ok(KeyPoll {
                presses: key.await?.into_iter().collect(),
                pressed_key: None,
            })
        })
    }

    /// Terminal-extension responses take precedence over keys in `poll_input` and `user_input`.
    fn take_response(&self) -> Option<String> {
        None
    }

    fn is_capturing_keys(&self) -> bool {
        false
    }

    /// The newest terminal-extension snapshot during key capture, which carries `presses` and `pressed_keys`.
    fn capture_keys(&self, presses: Vec<String>, pressed_keys: Vec<String>) -> String {
        let _ = (presses, pressed_keys);

        String::new()
    }
}
