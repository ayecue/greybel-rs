use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use duplex_core::{Channel, Driver, ErrorCode, Peer, Protocol, VersionRefusal};
use futures_channel::oneshot;

/// The acknowledgement of a protocol's provider.
pub type Ack<P> = <<P as Peer>::Protocol as Protocol>::Ack;

/// The opening of a channel, as a client waits for it.
pub struct Acknowledgement;

/// Why a channel didn't open: the provider's refusal or the channel's end, with the provider's version when it refused
/// the client's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenFailure {
    pub code: ErrorCode,
    pub version_refusal: Option<VersionRefusal>,
}

impl OpenFailure {
    const fn of_code(code: ErrorCode) -> Self {
        Self {
            code,
            version_refusal: None,
        }
    }
}

impl fmt::Display for OpenFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.version_refusal {
            Some(refusal) => write!(formatter, "{refusal}"),
            None => formatter.write_str(self.code.message()),
        }
    }
}

impl Acknowledgement {
    /// Waits for `channel` to connect; the provider's acknowledgement, or why it failed or closed.
    ///
    /// # Errors
    ///
    /// Returns the failure of a channel that didn't connect.
    pub async fn of<P: Peer, D: Driver>(
        channel: &Channel<P, D>,
    ) -> Result<Option<Ack<P>>, OpenFailure> {
        let (sender, receiver) = oneshot::channel();
        let sender = Rc::new(RefCell::new(Some(sender)));
        let settle = move |result: Result<Option<Ack<P>>, OpenFailure>| {
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(result);
            }
        };
        let hooks = [
            channel.on_ack({
                let settle = settle.clone();

                move |active| settle(Ok(active.ack().cloned()))
            }),
            channel.on_failure({
                let settle = settle.clone();

                move |failure| {
                    settle(Err(OpenFailure {
                        code: failure.reason(),
                        version_refusal: failure.version_refusal().cloned(),
                    }));
                }
            }),
            channel.on_close(move |end| settle(Err(OpenFailure::of_code(end.reason())))),
        ];
        let result = receiver
            .await
            .unwrap_or_else(|_| Err(OpenFailure::of_code(ErrorCode::ClosedChannel)));

        for hook in hooks {
            channel.remove_hook(hook);
        }

        result
    }
}
