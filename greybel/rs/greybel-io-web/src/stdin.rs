use std::borrow::Cow;
use std::io;
use std::rc::Rc;

use duplex_core::{Channel, Driver, Error};
use duplex_driver_web::PostMessage;
use greybel_io::{Echo, InputFuture, Key, ReadFailure, Stdin, Stdout};

use crate::protocol::{PollKey, Program, ReadKey, ReadLine};

pub struct PageStdin<D: Driver = PostMessage> {
    channel: Channel<Program, D>,
    stdout: Rc<dyn Stdout>,
}

impl<D: Driver> PageStdin<D> {
    #[must_use]
    pub fn new(channel: &Channel<Program, D>, stdout: Rc<dyn Stdout>) -> Self {
        Self {
            channel: channel.clone(),
            stdout,
        }
    }
}

impl<D: Driver> Stdin for PageStdin<D> {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.stdout.flush();

        let response = self.channel.send(&ReadLine {
            prompt: Cow::Borrowed(prompt),
            echo,
        });

        Box::pin(async move {
            let response =
                response.map_err(|error| io::Error::from(InputError(error.with_failure())))?;

            response
                .await
                .map_err(|error| io::Error::from(InputError(error)))
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.stdout.flush();

        let response = self.channel.send(&ReadKey {
            prompt: Cow::Borrowed(prompt),
        });

        Box::pin(async move {
            let response =
                response.map_err(|error| io::Error::from(InputError(error.with_failure())))?;

            response
                .await
                .map_err(|error| io::Error::from(InputError(error)))
        })
    }

    /// Requests the page's key for a poll: the key pressed since the previous poll, else the key still down. A page
    /// without key polling (io 1.0) returns no key.
    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let response = self.channel.send(&PollKey {});

        Box::pin(async move {
            let Ok(response) = response else {
                return Ok(None);
            };

            Ok(response.await.ok().and_then(|result| result.key))
        })
    }
}

const CANCEL_MESSAGE: &str = "the input was cancelled";

/// A failed read of the page's input.
struct InputError(Error<ReadFailure>);

impl From<InputError> for io::Error {
    fn from(InputError(error): InputError) -> Self {
        match error {
            Error::Failure(ReadFailure::Cancellation) => {
                Self::new(io::ErrorKind::Interrupted, CANCEL_MESSAGE)
            }
            Error::Rejection(code) => Self::new(io::ErrorKind::Interrupted, code.message()),
            Error::ChannelEnd(code) => Self::new(io::ErrorKind::BrokenPipe, code.message()),
            Error::Encode(_) | Error::Decode(_) | Error::Invalid(_) => {
                Self::new(io::ErrorKind::InvalidData, error)
            }
            Error::Unavailable => Self::new(io::ErrorKind::Unsupported, error),
        }
    }
}
