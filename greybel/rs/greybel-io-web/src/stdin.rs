use std::borrow::Cow;
use std::io;
use std::rc::Rc;

use duplex_core::{Channel, Driver, Error};
use duplex_driver_web::PostMessageDriver;
use greybel_io::{Echo, InputFuture, Key, KeyPoll, ReadFailure, Stdin, Stdout};

use crate::protocol::{PollKey, Program, ReadKey, ReadLine};

pub struct PageStdin<D: Driver = PostMessageDriver> {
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
                response.map_err(|error| io::Error::from(InputError(error.cast_failure())))?;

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
                response.map_err(|error| io::Error::from(InputError(error.cast_failure())))?;

            response
                .await
                .map_err(|error| io::Error::from(InputError(error)))
        })
    }

    /// The page returns the key pressed since the previous poll, else the key still down; io 1.0 pages return no key.
    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let response = self.channel.send(&PollKey {});

        Box::pin(async move {
            let Ok(response) = response else {
                return Ok(None);
            };

            Ok(response.await.ok().and_then(|result| result.key))
        })
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let response = self.channel.send(&PollKey {});

        Box::pin(async move {
            let Ok(response) = response else {
                return Ok(KeyPoll::default());
            };
            let Ok(result) = response.await else {
                return Ok(KeyPoll::default());
            };

            Ok(match result.presses {
                Some(presses) => KeyPoll {
                    key: result.key,
                    presses,
                    pressed_keys: result.pressed_keys.unwrap_or_default(),
                },
                None => KeyPoll {
                    key: result.key,
                    presses: result.key.into_iter().collect(),
                    pressed_keys: result.pressed_keys.unwrap_or_default(),
                },
            })
        })
    }
}

const CANCEL_MESSAGE: &str = "the input was cancelled";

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
