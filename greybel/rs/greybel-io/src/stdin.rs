use std::future::Future;
use std::io;
use std::pin::Pin;

use crate::types::{Echo, Key};

pub type InputFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>>>>;

pub trait Stdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String>;

    fn read_key(&self, prompt: &str) -> InputFuture<Key>;

    fn try_read_key(&self, prompt: &str) -> InputFuture<Option<Key>> {
        let _ = prompt;

        Box::pin(async { Ok(None) })
    }

    /// Terminal-extension responses take precedence over keys in `poll_input` and `user_input`.
    fn take_response(&self) -> Option<String> {
        None
    }
}
